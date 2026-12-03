"""Respostas do review (versão 3) e o que o leitor do review.md reaproveita daqui.

`respostas.json` guarda o que o dono fez na página: seções aprovadas, anotações com a conversa, decisões e o
comentário geral. Só a classe Respostas escreve nele. `replicas.json` é a resposta do agente a cada anotação, lida
ao abrir a rodada seguinte. Spec: docs/specs/2026-12-03-review-design.md.
"""
from __future__ import annotations

import json
import os
import re
import tempfile
from datetime import datetime
from pathlib import Path

VERSAO = 3
MAX_LEGENDA = 120   # legenda de evidência e o `alvo` do cabeçalho
MAX_ROTULO = 160    # rótulo de opção e o `veredito` do cabeçalho
MAX_PERGUNTA = 160
MAX_DETALHE = 300
MAX_CONTEXTO = 600
MAX_ARQUIVO_TEXTO = 1_000_000
MAX_REVIEW = 1_000_000
MAX_PATCH = 5_000_000
MAX_RESPOSTA = 20_000
MAX_ANOTACOES = 500
MAX_TRECHO = 4_000
HUNK_RE = re.compile(r"^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@")
ID_RE = re.compile(r"^[a-z0-9._-]{1,64}$")
COMMIT_RE = re.compile(r"^[0-9a-f]{7,40}$")
EXT_IMAGEM = {".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg"}
EXT_VIDEO = {".mp4", ".webm"}
TIPOS_ANOTACAO = ("comentario", "pergunta", "riscar", "joinha")
PEDIDOS = ("comentario", "pergunta", "riscar")  # joinha nunca é pedido
ESTADOS_REPLICA = ("feito", "respondido", "pendente")
BLOCOS_DE_TEXTO = ("md", "log", "diff")


class ErroSessao(Exception):
    def __init__(self, erros: list[str]):
        super().__init__("\n".join(erros))
        self.erros = erros


def caminho_evidencia(pasta: Path, relativo: str) -> Path | None:
    """Arquivo dentro de <pasta>/evidencias, já resolvido (symlinks incluídos), ou None se sair dela."""
    base = (pasta / "evidencias").resolve()
    try:
        alvo = (base / relativo).resolve()
    except (OSError, ValueError):
        return None
    if alvo == base or base not in alvo.parents:
        return None
    return alvo


def parse_diff(texto: str) -> list[dict]:
    """Diff unificado → [{arquivo, hunks: [{cabecalho, linhas: [{tipo, antigo, novo, texto}]}]}].

    Tolerante: o que não é diff unificado devolve lista vazia, e a tela mostra o texto cru."""
    arquivos: list[dict] = []
    atual: dict | None = None
    hunk: dict | None = None
    antigo = novo = 0
    for linha in texto.splitlines():
        if linha.startswith("diff --git "):
            m = re.match(r"^diff --git a/.+? b/(.+)$", linha)
            atual, hunk = {"arquivo": m.group(1) if m else "", "hunks": []}, None
            arquivos.append(atual)
            continue
        if (hunk is None or not hunk["linhas"] or linha.startswith("--- a/")) and linha.startswith("--- "):
            hunk = None
            continue
        if linha.startswith("+++ ") and hunk is None:
            if atual is None or atual["hunks"]:  # diff sem o cabeçalho "diff --git"
                atual = {"arquivo": "", "hunks": []}
                arquivos.append(atual)
            if not atual["arquivo"]:
                nome = linha[4:].split("\t")[0].strip()
                atual["arquivo"] = nome[2:] if nome.startswith(("a/", "b/")) else nome
            continue
        m = HUNK_RE.match(linha)
        if m and atual is not None:
            antigo, novo = int(m.group(1)), int(m.group(2))
            hunk = {"cabecalho": linha, "linhas": []}
            atual["hunks"].append(hunk)
            continue
        if hunk is None or not linha or linha[0] not in " +-":
            continue  # "\ No newline at end of file", index, mode...
        tipo, corpo = linha[0], linha[1:]
        hunk["linhas"].append({"tipo": tipo, "antigo": antigo if tipo != "+" else None,
                               "novo": novo if tipo != "-" else None, "texto": corpo})
        if tipo != "+":
            antigo += 1
        if tipo != "-":
            novo += 1
    return [a for a in arquivos if a["hunks"]]


def _agora() -> str:
    return datetime.now().astimezone().isoformat(timespec="seconds")


def _int(v: object) -> bool:
    return isinstance(v, int) and not isinstance(v, bool)


def _num(v: object, minimo: float, maximo: float) -> bool:
    return isinstance(v, (int, float)) and not isinstance(v, bool) and minimo <= v <= maximo


def _ler_respostas(arquivo: Path) -> dict | None:
    """O respostas.json da versão 3, ou None se não existe ou não dá para aproveitar."""
    try:
        doc = json.loads(arquivo.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError, UnicodeDecodeError):
        return None
    ok = (isinstance(doc, dict) and doc.get("versao") == VERSAO and _int(doc.get("rodada")) and doc["rodada"] >= 1
          and isinstance(doc.get("comentario_geral"), str)
          and all(isinstance(doc.get(k), dict) for k in ("secoes", "lido", "decisoes"))
          and isinstance(doc.get("anotacoes"), list)
          and all(isinstance(a, dict) and isinstance(a.get("id"), str) and isinstance(a.get("conversa"), list)
                  and all(isinstance(m, dict) for m in a["conversa"]) for a in doc["anotacoes"]))
    return doc if ok else None


def _replicas(pasta: Path, rodada_que_abre: int, ids: set[str]) -> tuple[dict[str, dict], list[str]]:
    """replicas.json → ({id da anotação: {estado, texto, commit?}}, erros). Sem o arquivo, nada a juntar."""
    arquivo = pasta / "replicas.json"
    if not arquivo.is_file():
        return {}, []
    if rodada_que_abre <= 1:
        return {}, ["replicas.json: não há rodada anterior para responder"]
    try:
        doc = json.loads(arquivo.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        return {}, [f"replicas.json: JSON inválido (linha {e.lineno}, coluna {e.colno})"]
    except UnicodeDecodeError:
        return {}, ["replicas.json: precisa ser UTF-8"]
    if not isinstance(doc, dict):
        return {}, ["replicas.json: precisa ser um objeto"]
    erros: list[str] = []
    rodada = doc.get("rodada")
    if not _int(rodada) or rodada != rodada_que_abre - 1:
        erros.append(f"rodada: é {rodada!r}, e o arquivo precisa responder à rodada {rodada_que_abre - 1}")
    replicas = doc.get("replicas")
    if not isinstance(replicas, dict):
        return {}, erros + ["replicas: precisa ser um objeto"]
    limpas: dict[str, dict] = {}
    for an_id, r in replicas.items():
        o = f"replicas.{an_id}"
        if an_id not in ids:
            erros.append(f"{o}: anotação não existe")
            continue
        if not isinstance(r, dict):
            erros.append(f"{o}: precisa ser um objeto")
            continue
        estado, texto, commit = r.get("estado"), r.get("texto"), r.get("commit")
        if estado not in ESTADOS_REPLICA:
            erros.append(f"{o}.estado: use feito, respondido ou pendente")
        if not isinstance(texto, str) or not texto.strip():
            erros.append(f"{o}.texto: obrigatório")
        elif len(texto) > MAX_RESPOSTA:
            erros.append(f"{o}.texto: no máximo {MAX_RESPOSTA} caracteres")
        if commit is not None and not (isinstance(commit, str) and COMMIT_RE.match(commit)):
            erros.append(f"{o}.commit: de 7 a 40 hexadecimais")
        limpas[an_id] = {"estado": estado, "texto": texto, **({"commit": commit} if commit else {})}
    return limpas, erros


def conferir_replicas(pasta: Path, rodada_que_abre: int | None = None) -> list[str]:
    """Erros do replicas.json. Sem `rodada_que_abre`, ela sai do respostas.json: a gravada, mais 1 se já foi enviada."""
    pasta = Path(pasta)
    doc = _ler_respostas(pasta / "respostas.json")
    if rodada_que_abre is None:
        rodada_que_abre = 1 if doc is None else doc["rodada"] + bool(doc.get("enviado_em"))
    return _replicas(pasta, rodada_que_abre, {a["id"] for a in doc["anotacoes"]} if doc else set())[1]


def _juntar(conversa: list[dict], replica: dict, rodada: int) -> None:
    """Põe a réplica do agente na conversa: troca a dele desta rodada, ou acrescenta. Abrir de novo não duplica."""
    nova = {"de": "agente", **replica, "rodada": rodada}
    for i, m in enumerate(conversa):
        if m.get("de") == "agente" and m.get("rodada") == rodada:
            if {k: v for k, v in m.items() if k != "em"} != nova:
                conversa[i] = {**nova, "em": _agora()}
            return
    conversa.append({**nova, "em": _agora()})


class Respostas:
    """respostas.json: só este objeto escreve. Cada gravação reescreve o arquivo inteiro de forma atômica."""

    def __init__(self, pasta: Path, doc_review: dict):
        self.pasta = Path(pasta)
        self.arquivo = self.pasta / "respostas.json"
        self.hashes: dict[str, str] = {s["id"]: s["hash"] for s in doc_review["secoes"]}
        # "inicio" é a abertura: recebe anotação, mas não se aprova.
        self.blocos: dict[str, list[dict]] = {"inicio": doc_review["abertura"],
                                              **{s["id"]: s["blocos"] for s in doc_review["secoes"]}}
        self.decisoes = {b["id"]: b for blocos in self.blocos.values() for b in blocos if b["tipo"] == "decidir"}
        self.doc: dict = {}

    def abrir(self) -> dict:
        doc = _ler_respostas(self.arquivo)
        if doc is None:
            if self.arquivo.exists():  # versão antiga ou arquivo estragado: fica ao lado em vez de sumir
                os.replace(self.arquivo, self.arquivo.with_name("respostas.json.descartado"))
            doc = {"versao": VERSAO, "rodada": 1, "enviado_em": None, "veredito": None, "comentario_geral": "",
                   "secoes": {}, "lido": {}, "decisoes": {}, "anotacoes": []}
        elif doc.get("enviado_em"):  # a rodada só soma depois de um envio
            doc.update(rodada=doc["rodada"] + 1, enviado_em=None, veredito=None)
        doc.setdefault("enviado_em", None)
        doc.setdefault("veredito", None)
        # Aprovação vale para o texto que foi lido: seção que mudou (ou sumiu) volta a esperar.
        doc["secoes"] = {k: v for k, v in doc["secoes"].items()
                         if isinstance(v, dict) and v.get("hash") == self.hashes.get(k)}
        replicas, erros = _replicas(self.pasta, doc["rodada"], {a["id"] for a in doc["anotacoes"]})
        if erros:
            raise ErroSessao(erros)
        for an in doc["anotacoes"]:
            if an["id"] in replicas:
                _juntar(an["conversa"], replicas[an["id"]], doc["rodada"])
        self.doc = doc
        self._escrever()
        return self.doc

    def documento(self) -> dict:
        return self.doc

    def estado_secoes(self) -> dict[str, dict]:
        lido, rodada = self.doc["lido"], self.doc["rodada"]
        estados = {}
        for sid, h in self.hashes.items():
            aprovada = sid in self.doc["secoes"]
            estados[sid] = {"estado": "aprovada" if aprovada else "pendente",
                            "mudou": not aprovada and sid in lido and lido[sid] != h,
                            "nova": not aprovada and rodada >= 2 and sid not in lido}
        return estados

    def aprovar(self, secao_id: str) -> str:
        em = _agora()
        self.doc["secoes"][secao_id] = {"estado": "aprovada", "hash": self.hashes[secao_id], "em": em,
                                        "rodada": self.doc["rodada"]}  # KeyError: seção inexistente
        self._escrever()
        return em

    def desaprovar(self, secao_id: str) -> None:
        self.hashes[secao_id]
        self.doc["secoes"].pop(secao_id, None)
        self._escrever()

    def anotar(self, an_id: str, corpo: dict) -> dict:
        """Cria a anotação ou atualiza o tipo e o texto do dono. Levanta ValueError no formato `campo: motivo`."""
        if not isinstance(an_id, str) or not ID_RE.match(an_id):
            raise ValueError("id: use [a-z0-9._-], até 64 caracteres")
        if not isinstance(corpo, dict):
            raise ValueError("corpo: precisa ser um objeto")
        tipo = corpo.get("tipo")
        if tipo not in TIPOS_ANOTACAO:
            raise ValueError("tipo: use comentario, pergunta, riscar ou joinha")
        texto = corpo.get("texto")
        if texto is None:
            texto = ""
        if not isinstance(texto, str) or len(texto) > MAX_RESPOSTA:
            raise ValueError(f"texto: texto de até {MAX_RESPOSTA} caracteres")
        if tipo in ("comentario", "pergunta") and not texto.strip():
            raise ValueError(f"texto: obrigatório em {tipo}")
        anotacoes = self.doc["anotacoes"]
        i = next((k for k, a in enumerate(anotacoes) if a["id"] == an_id), None)
        # O alvo é fixado na criação: a seção ou o bloco podem ter mudado desde então, e responder continua valendo.
        alvo = (self._alvo(corpo) if i is None
                else {k: v for k, v in anotacoes[i].items() if k not in ("id", "tipo", "conversa")})
        if tipo == "riscar" and "trecho" not in alvo:
            raise ValueError("trecho: obrigatório em riscar")
        if tipo not in ("comentario", "pergunta") and not any(k in alvo for k in ("ancora", "linhas", "regiao")):
            raise ValueError("tipo: na seção ou no arquivo inteiro só vale comentario ou pergunta")
        if i is None and len(anotacoes) >= MAX_ANOTACOES:
            raise ValueError(f"anotacoes: no máximo {MAX_ANOTACOES}")

        # A página manda só o texto do dono. Ele substitui a mensagem dele desta rodada; depois de uma mensagem do
        # agente, ou numa rodada nova, entra como mensagem nova. Mensagem do agente nunca é alterada aqui.
        rodada = self.doc["rodada"]
        conversa = list(anotacoes[i]["conversa"]) if i is not None else []
        minha = bool(conversa) and conversa[-1].get("de") == "dono" and conversa[-1].get("rodada") == rodada
        if texto.strip():
            msg = {"de": "dono", "texto": texto, "rodada": rodada, "em": _agora()}
            if minha:
                conversa[-1] = msg
            else:
                conversa.append(msg)
        elif minha:
            conversa.pop()
        an = {"id": an_id, "tipo": tipo, **alvo, "conversa": conversa}
        if i is None:
            anotacoes.append(an)
        else:
            anotacoes[i] = an
        self._escrever()
        return an

    def _alvo(self, corpo: dict) -> dict:
        """Onde a anotação aponta: um trecho, linhas ou região de um bloco; a seção inteira; ou um arquivo do modal."""
        secao = corpo.get("secao")
        if not isinstance(secao, str) or secao not in self.blocos:
            raise ValueError(f"secao: '{secao}' não existe")
        bloco, arquivo, trecho = corpo.get("bloco"), corpo.get("arquivo"), corpo.get("trecho")
        ancora, linhas, regiao = corpo.get("ancora"), corpo.get("linhas"), corpo.get("regiao")
        alvos = [k for k, v in (("ancora", ancora), ("linhas", linhas), ("regiao", regiao)) if v is not None]
        if len(alvos) > 1:
            raise ValueError("alvo: use só um entre ancora, linhas e regiao")
        if bloco is not None and arquivo is not None:
            raise ValueError("alvo: use bloco ou arquivo, não os dois")
        alvo: dict = {"secao": secao, "bloco": bloco, "arquivo": arquivo}
        if trecho is not None:
            if not isinstance(trecho, str) or not trecho or len(trecho) > MAX_TRECHO:
                raise ValueError(f"trecho: texto de até {MAX_TRECHO} caracteres")
            alvo["trecho"] = trecho
        tipo_bloco = None
        if arquivo is not None:
            if (not isinstance(arquivo, str) or not arquivo or arquivo.startswith("/") or "\\" in arquivo
                    or ".." in arquivo.split("/")):
                raise ValueError("arquivo: caminho relativo ao repositório, sem '..'")
            if alvos not in ([], ["linhas"]):
                raise ValueError("arquivo: num arquivo só vale linhas")
        elif bloco is not None:
            blocos = self.blocos[secao]
            if not _int(bloco) or not 0 <= bloco < len(blocos):
                raise ValueError(f"bloco: de 0 a {len(blocos) - 1}")
            if not alvos:
                raise ValueError("bloco: aponte um trecho, linhas ou região")
            tipo_bloco = blocos[bloco]["tipo"]
        elif alvos or trecho is not None:
            raise ValueError("bloco: obrigatório com trecho, linhas ou região")
        if ancora is not None:
            if not (isinstance(ancora, dict) and _int(ancora.get("de")) and _int(ancora.get("ate"))
                    and 0 <= ancora["de"] < ancora["ate"]):
                raise ValueError("ancora: {de >= 0, ate > de}")
            if tipo_bloco not in BLOCOS_DE_TEXTO:
                raise ValueError("ancora: só em bloco de texto, log ou diff")
            if trecho is None:
                raise ValueError("trecho: obrigatório com ancora")
            alvo["ancora"] = {"de": ancora["de"], "ate": ancora["ate"]}
        if linhas is not None:
            if not (isinstance(linhas, dict) and isinstance(linhas.get("arquivo"), str)
                    and linhas.get("lado") in ("novo", "antigo") and _int(linhas.get("de")) and _int(linhas.get("ate"))
                    and 1 <= linhas["de"] <= linhas["ate"]):
                raise ValueError("linhas: {arquivo, lado: novo|antigo, de >= 1, ate >= de}")
            if arquivo is None and tipo_bloco != "diff":
                raise ValueError("linhas: só em bloco de diff")
            if arquivo is not None and linhas["arquivo"] != arquivo:
                raise ValueError("linhas: o arquivo das linhas precisa ser o do alvo")
            alvo["linhas"] = {k: linhas[k] for k in ("arquivo", "lado", "de", "ate")}
        if regiao is not None:
            if not (isinstance(regiao, dict) and all(_num(regiao.get(k), 0, 1) for k in ("x", "y", "w", "h"))
                    and regiao["x"] + regiao["w"] <= 1.0001 and regiao["y"] + regiao["h"] <= 1.0001):
                raise ValueError("regiao: x, y, w, h entre 0 e 1, dentro da imagem")
            if tipo_bloco != "imagem":
                raise ValueError("regiao: só em imagem")
            alvo["regiao"] = {k: regiao[k] for k in ("x", "y", "w", "h")}
        return alvo

    def remover_anotacao(self, an_id: str) -> None:
        restam = [a for a in self.doc["anotacoes"] if a["id"] != an_id]
        if len(restam) == len(self.doc["anotacoes"]):
            raise KeyError(an_id)
        self.doc["anotacoes"] = restam
        self._escrever()

    def decidir(self, dec_id: str, corpo: dict) -> str:
        decisao = self.decisoes[dec_id]  # KeyError: decisão inexistente
        if not isinstance(corpo, dict):
            raise ValueError("corpo: precisa ser um objeto")
        opcao, texto = corpo.get("opcao"), corpo.get("texto")
        if texto is None:
            texto = ""
        if not isinstance(texto, str) or len(texto) > MAX_RESPOSTA:
            raise ValueError(f"texto: texto de até {MAX_RESPOSTA} caracteres")
        if opcao is not None and opcao not in [o["id"] for o in decisao["opcoes"]]:
            raise ValueError(f"opcao: '{opcao}' não existe")
        if opcao is None and not texto.strip():
            raise ValueError("opcao: escolha uma opção ou escreva um texto")
        em = _agora()
        self.doc["decisoes"][dec_id] = {"opcao": opcao, "texto": texto, "em": em, "rodada": self.doc["rodada"]}
        self._escrever()
        return em

    def desfazer_decisao(self, dec_id: str) -> None:
        self.decisoes[dec_id]
        self.doc["decisoes"].pop(dec_id, None)
        self._escrever()

    def comentario_geral(self, texto: object) -> None:
        if not isinstance(texto, str) or len(texto) > MAX_RESPOSTA:
            raise ValueError(f"texto: texto de até {MAX_RESPOSTA} caracteres")
        self.doc["comentario_geral"] = texto
        self._escrever()

    def enviar(self) -> dict:
        self.doc["enviado_em"] = _agora()
        self.doc["lido"] = dict(self.hashes)  # foto do que foi lido: na rodada seguinte diz o que mudou
        self.doc["veredito"] = self._veredito()
        self._escrever()
        return self.doc

    def _veredito(self) -> str:
        # Pedido aberto: comentário, pergunta ou risco cuja última mensagem não é do agente (ou sem mensagem).
        if any(a.get("tipo") in PEDIDOS and (not a["conversa"] or a["conversa"][-1].get("de") != "agente")
               for a in self.doc["anotacoes"]):
            return "mudancas"
        completo = (all(s in self.doc["secoes"] for s in self.hashes)
                    and all(d in self.doc["decisoes"] for d in self.decisoes))
        return "aprovada" if completo else "pendente"

    def _escrever(self) -> None:
        fd, tmp = tempfile.mkstemp(prefix="respostas.", suffix=".tmp", dir=self.arquivo.parent)
        try:
            with os.fdopen(fd, "w", encoding="utf-8") as f:
                json.dump(self.doc, f, ensure_ascii=False, indent=2)
                f.write("\n")
            os.replace(tmp, self.arquivo)
        except BaseException:
            Path(tmp).unlink(missing_ok=True)
            raise
