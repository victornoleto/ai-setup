"""Contrato da pasta de sessão do review (v2, lê v1) e persistência das respostas.

A conferência é feita à mão, sem dependência: acumula todos os erros antes de recusar, cada um no formato
`caminho.do.campo: motivo`. O JSON Schema em schema/sessao.v2.json descreve o mesmo contrato para quem gera a pasta;
não é usado em runtime. Spec: docs/specs/2026-11-23-valida-design.md.
"""
from __future__ import annotations

import json
import os
import re
import tempfile
from datetime import datetime
from pathlib import Path

VERSAO = 2
VERSOES_ACEITAS = (1, 2)
MAX_TITULO = 120
MAX_TITULO_ITEM = 160
MAX_CONTEXTO_GRUPO = 300
MAX_CONTEXTO = 600
MAX_TEXTO_INLINE = 200_000
MAX_ARQUIVO_TEXTO = 1_000_000
MAX_REVIEW = 1_000_000
MAX_PATCH = 5_000_000
MAX_PERGUNTA = 160
MAX_RESPOSTA = 20_000
MAX_ANOTACOES = 200
MAX_TRECHO = 4_000
MAX_ANCORA = 4_000
ALVO_RE = re.compile(r"^(contexto|agente|evidencia:(\d{1,3}))$")
HUNK_RE = re.compile(r"^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@")
ID_RE = re.compile(r"^[a-z0-9._-]{1,64}$")
EXT_IMAGEM = {".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg"}
EXT_VIDEO = {".mp4", ".webm"}
TIPOS_EVIDENCIA = ("imagem", "antes_depois", "log", "diff", "video")
ESTADOS = ("aprovado", "mudanca", "pulado", "decidido")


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


def _arquivo_manifesto(pasta: Path, rel: object) -> Path | None:
    """`arquivo` do manifesto é relativo à pasta e precisa começar em evidencias/."""
    if not isinstance(rel, str) or rel.startswith("/") or not rel.startswith("evidencias/"):
        return None
    return caminho_evidencia(pasta, rel[len("evidencias/"):])


def _texto(erros: list[str], obj: dict, campo: str, onde: str, maximo: int, obrigatorio: bool = True) -> None:
    v = obj.get(campo)
    if v is None:
        if obrigatorio:
            erros.append(f"{onde}{campo}: obrigatório")
        return
    if not isinstance(v, str) or (obrigatorio and not v.strip()):
        erros.append(f"{onde}{campo}: precisa ser texto")
    elif len(v) > maximo:
        erros.append(f"{onde}{campo}: no máximo {maximo} caracteres")


def _conferir_arquivo(erros: list[str], pasta: Path, ev: dict, campo: str, onde: str, exts: set[str] | None,
                      tipo: str) -> None:
    rel = ev.get(campo)
    if not isinstance(rel, str):
        erros.append(f"{onde}.{campo}: obrigatório")
        return
    alvo = _arquivo_manifesto(pasta, rel)
    if alvo is None:
        erros.append(f"{onde}.{campo}: fora de evidencias/")
        return
    if exts is not None and alvo.suffix.lower() not in exts:
        erros.append(f"{onde}.{campo}: extensão não aceita para {tipo}")
        return
    if not alvo.is_file():
        erros.append(f"{onde}.{campo}: não existe")
    elif exts is None and alvo.stat().st_size > MAX_ARQUIVO_TEXTO:
        erros.append(f"{onde}.{campo}: arquivo de texto acima de 1 MB")


def _conferir_evidencias(erros: list[str], pasta: Path, item: dict, onde: str) -> None:
    evs = item.get("evidencias")
    if evs is None:
        return
    if not isinstance(evs, list):
        erros.append(f"{onde}.evidencias: precisa ser lista")
        return
    for j, ev in enumerate(evs):
        e = f"{onde}.evidencias[{j}]"
        if not isinstance(ev, dict):
            erros.append(f"{e}: precisa ser objeto")
            continue
        tipo = ev.get("tipo")
        _texto(erros, ev, "legenda", f"{e}.", MAX_TITULO, obrigatorio=False)
        if tipo == "imagem":
            _conferir_arquivo(erros, pasta, ev, "arquivo", e, EXT_IMAGEM, "imagem")
        elif tipo == "video":
            _conferir_arquivo(erros, pasta, ev, "arquivo", e, EXT_VIDEO, "video")
        elif tipo == "antes_depois":
            _conferir_arquivo(erros, pasta, ev, "antes", e, EXT_IMAGEM, "imagem")
            _conferir_arquivo(erros, pasta, ev, "depois", e, EXT_IMAGEM, "imagem")
        elif tipo in ("log", "diff"):
            tem_arq, tem_txt = "arquivo" in ev, "texto" in ev
            if tem_arq and tem_txt:
                erros.append(f"{e}: use arquivo ou texto, não os dois")
            elif tem_arq:
                _conferir_arquivo(erros, pasta, ev, "arquivo", e, None, tipo)
            elif tem_txt:
                _texto(erros, ev, "texto", f"{e}.", MAX_TEXTO_INLINE)
            else:
                erros.append(f"{e}: use arquivo ou texto")
        else:
            erros.append(f"{e}.tipo: use imagem, antes_depois, log, diff ou video")


def _conferir_opcoes(erros: list[str], item: dict, onde: str) -> None:
    ops = item.get("opcoes")
    if not isinstance(ops, list) or not 2 <= len(ops) <= 9:
        erros.append(f"{onde}.opcoes: de 2 a 9 opções")
        return
    ids: set[str] = set()
    recomendadas = 0
    for k, op in enumerate(ops):
        o = f"{onde}.opcoes[{k}]"
        if not isinstance(op, dict):
            erros.append(f"{o}: precisa ser objeto")
            continue
        oid = op.get("id")
        if not isinstance(oid, str) or not ID_RE.match(oid):
            erros.append(f"{o}.id: use [a-z0-9._-], até 64 caracteres")
        elif oid in ids:
            erros.append(f"{o}.id: repetido ('{oid}')")
        else:
            ids.add(oid)
        _texto(erros, op, "rotulo", f"{o}.", MAX_TITULO_ITEM)
        _texto(erros, op, "detalhe", f"{o}.", MAX_CONTEXTO_GRUPO, obrigatorio=False)
        if op.get("recomendada") is True:
            recomendadas += 1
    if recomendadas > 1:
        erros.append(f"{onde}.opcoes: no máximo uma recomendada")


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


def _conferir_agente(erros: list[str], item: dict, onde: str) -> None:
    ag = item.get("agente")
    if ag is None:
        return
    if not isinstance(ag, dict):
        erros.append(f"{onde}.agente: precisa ser objeto")
        return
    for campo in ("conferido", "nao_verificado"):
        v = ag.get(campo)
        if v is not None and (not isinstance(v, list) or not all(isinstance(x, str) for x in v)):
            erros.append(f"{onde}.agente.{campo}: precisa ser lista de textos")


def _conferir_arquivos(erros: list[str], item: dict, onde: str) -> None:
    v = item.get("arquivos")
    if v is not None and (not isinstance(v, list) or not all(isinstance(x, str) for x in v)):
        erros.append(f"{onde}.arquivos: precisa ser lista de textos")


def _ler(pasta: Path) -> tuple[dict | None, list[str]]:
    arq = pasta / "review.json"
    if not arq.is_file():
        return None, ["review.json: não existe"]
    try:
        m = json.loads(arq.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        return None, [f"review.json: JSON inválido (linha {e.lineno}, coluna {e.colno})"]
    except UnicodeDecodeError:
        return None, ["review.json: precisa ser UTF-8"]
    if not isinstance(m, dict):
        return None, ["review.json: precisa ser um objeto"]
    return m, []


def conferir(pasta: Path) -> list[str]:
    m, erros = _ler(Path(pasta))
    if m is None:
        return erros
    pasta = Path(pasta)
    if m.get("versao") not in VERSOES_ACEITAS:
        erros.append("versao: precisa ser 1 ou 2")
    _texto(erros, m, "titulo", "", MAX_TITULO)

    grupos = m.get("grupos")
    ids_grupo: set[str] = set()
    if not isinstance(grupos, list):
        erros.append("grupos: precisa ser lista")
        grupos = []
    for i, g in enumerate(grupos):
        o = f"grupos[{i}]"
        if not isinstance(g, dict):
            erros.append(f"{o}: precisa ser objeto")
            continue
        gid = g.get("id")
        if not isinstance(gid, str) or not gid.strip():
            erros.append(f"{o}.id: obrigatório")
        elif gid in ids_grupo:
            erros.append(f"{o}.id: repetido ('{gid}')")
        else:
            ids_grupo.add(gid)
        _texto(erros, g, "nome", f"{o}.", MAX_TITULO)
        _texto(erros, g, "contexto", f"{o}.", MAX_CONTEXTO_GRUPO, obrigatorio=False)

    itens = m.get("itens")
    if not isinstance(itens, list) or not itens:
        erros.append("itens: precisa ter ao menos um item")
        itens = []
    ids_item: set[str] = set()
    for i, it in enumerate(itens):
        o = f"itens[{i}]"
        if not isinstance(it, dict):
            erros.append(f"{o}: precisa ser objeto")
            continue
        iid = it.get("id")
        if not isinstance(iid, str) or not ID_RE.match(iid):
            erros.append(f"{o}.id: use [a-z0-9._-], até 64 caracteres")
        elif iid in ids_item:
            erros.append(f"{o}.id: repetido ('{iid}')")
        else:
            ids_item.add(iid)
        grupo = it.get("grupo")
        if grupo not in ids_grupo:
            erros.append(f"{o}.grupo: grupo '{grupo}' não existe")
        _texto(erros, it, "titulo", f"{o}.", MAX_TITULO_ITEM)
        _texto(erros, it, "contexto", f"{o}.", MAX_CONTEXTO)
        link = it.get("link")
        if link is not None and (not isinstance(link, str) or not re.match(r"^https?://\S+$", link)):
            erros.append(f"{o}.link: só http:// ou https://")
        tipo = it.get("tipo")
        if tipo == "decidir":
            _conferir_opcoes(erros, it, o)
        elif tipo != "validar":
            erros.append(f"{o}.tipo: use validar ou decidir")
        _conferir_evidencias(erros, pasta, it, o)
        _conferir_agente(erros, it, o)
        _conferir_arquivos(erros, it, o)
    return erros


def carregar(pasta: Path) -> dict:
    pasta = Path(pasta)
    erros = conferir(pasta)
    if erros:
        raise ErroSessao(erros)
    m, _ = _ler(pasta)
    assert m is not None
    for it in m["itens"]:
        if it["tipo"] == "decidir":
            it["opcoes"].sort(key=lambda o: o.get("recomendada") is not True)  # sort estável: só a recomendada sobe
        for ev in it.get("evidencias") or []:
            if ev["tipo"] == "diff":
                bruto = ev.get("texto")
                if bruto is None:
                    alvo = _arquivo_manifesto(pasta, ev["arquivo"])
                    bruto = alvo.read_text(encoding="utf-8", errors="replace") if alvo else ""
                ev["arquivos_diff"] = parse_diff(bruto)
    return {"titulo": m["titulo"], "grupos": m["grupos"], "itens": m["itens"]}


def _num(v: object, minimo: float, maximo: float) -> bool:
    return isinstance(v, (int, float)) and not isinstance(v, bool) and minimo <= v <= maximo


def _conferir_anotacoes(item: dict, anotacoes: object) -> list[dict]:
    """Valida as anotações de uma resposta; levanta ValueError no formato `anotacoes[i].campo: motivo`."""
    if anotacoes is None:
        return []
    if not isinstance(anotacoes, list):
        raise ValueError("anotacoes: precisa ser lista")
    if len(anotacoes) > MAX_ANOTACOES:
        raise ValueError(f"anotacoes: no máximo {MAX_ANOTACOES}")
    n_evs = len(item.get("evidencias") or [])
    ids: set[str] = set()
    limpas = []
    for i, an in enumerate(anotacoes):
        o = f"anotacoes[{i}]"
        if not isinstance(an, dict):
            raise ValueError(f"{o}: precisa ser objeto")
        aid = an.get("id")
        if not isinstance(aid, str) or not ID_RE.match(aid):
            raise ValueError(f"{o}.id: use [a-z0-9._-], até 64 caracteres")
        if aid in ids:
            raise ValueError(f"{o}.id: repetido ('{aid}')")
        ids.add(aid)
        m = ALVO_RE.match(an.get("alvo") or "") if isinstance(an.get("alvo"), str) else None
        if not m or (m.group(2) is not None and int(m.group(2)) >= n_evs):
            raise ValueError(f"{o}.alvo: use contexto, agente ou evidencia:N (N < {n_evs})")
        tipo = an.get("tipo")
        if tipo not in ("comentario", "riscar"):
            raise ValueError(f"{o}.tipo: use comentario ou riscar")
        texto = an.get("texto", "")
        if not isinstance(texto, str) or len(texto) > MAX_RESPOSTA:
            raise ValueError(f"{o}.texto: texto de até {MAX_RESPOSTA} caracteres")
        if tipo == "comentario" and not texto.strip():
            raise ValueError(f"{o}.texto: obrigatório em comentario")
        limpa = {"id": aid, "alvo": an["alvo"], "tipo": tipo}
        trecho = an.get("trecho")
        if trecho is not None:
            if not isinstance(trecho, str) or len(trecho) > MAX_TRECHO:
                raise ValueError(f"{o}.trecho: texto de até {MAX_TRECHO} caracteres")
            limpa["trecho"] = trecho
        linhas = an.get("linhas")
        if linhas is not None:
            ok = (isinstance(linhas, dict) and isinstance(linhas.get("arquivo"), str)
                  and linhas.get("lado") in ("novo", "antigo")
                  and isinstance(linhas.get("de"), int) and isinstance(linhas.get("ate"), int)
                  and 1 <= linhas["de"] <= linhas["ate"])
            if not ok:
                raise ValueError(f"{o}.linhas: {{arquivo, lado: novo|antigo, de >= 1, ate >= de}}")
            limpa["linhas"] = {k: linhas[k] for k in ("arquivo", "lado", "de", "ate")}
        regiao = an.get("regiao")
        if regiao is not None:
            ok = isinstance(regiao, dict) and all(_num(regiao.get(k), 0, 1) for k in ("x", "y", "w", "h"))
            if not ok or regiao["x"] + regiao["w"] > 1.0001 or regiao["y"] + regiao["h"] > 1.0001:
                raise ValueError(f"{o}.regiao: x, y, w, h entre 0 e 1, dentro da imagem")
            limpa["regiao"] = {k: regiao[k] for k in ("x", "y", "w", "h")}
        ancora = an.get("ancora")
        if ancora is not None:
            if len(json.dumps(ancora)) > MAX_ANCORA:
                raise ValueError(f"{o}.ancora: grande demais")
            limpa["ancora"] = ancora  # opaca: só a tela lê, para redesenhar o destaque
        if texto:
            limpa["texto"] = texto
        limpas.append(limpa)
    return limpas


def _agora() -> str:
    return datetime.now().astimezone().isoformat(timespec="seconds")


class Respostas:
    """respostas.json: só este objeto escreve. Cada gravação reescreve o arquivo inteiro de forma atômica."""

    def __init__(self, pasta: Path, sessao: dict):
        self.arquivo = Path(pasta) / "respostas.json"
        self.itens = {it["id"]: it for it in sessao["itens"]}
        self.doc: dict = {}

    def abrir(self) -> dict:
        doc = None
        if self.arquivo.is_file():
            try:
                doc = json.loads(self.arquivo.read_text(encoding="utf-8"))
            except (json.JSONDecodeError, UnicodeDecodeError):
                doc = None
        if not isinstance(doc, dict) or not isinstance(doc.get("respostas"), dict):
            self.doc = {"versao": VERSAO, "rodada": 1, "enviado_em": None, "comentario_geral": "", "respostas": {}}
        else:
            geral = doc.get("comentario_geral")
            self.doc = {"versao": VERSAO, "rodada": int(doc.get("rodada", 0)) + 1, "enviado_em": None,
                        "comentario_geral": geral if isinstance(geral, str) else "", "respostas": doc["respostas"]}
        self._escrever()
        return self.doc

    def documento(self) -> dict:
        return self.doc

    def gravar(self, item_id: str, corpo: dict) -> str:
        item = self.itens[item_id]  # KeyError: item inexistente
        estado = corpo.get("estado")
        if estado not in ESTADOS:
            raise ValueError("estado: use aprovado, mudanca, pulado ou decidido")
        tipo = item["tipo"]
        if (tipo == "decidir" and estado == "aprovado") or (tipo == "validar" and estado == "decidido"):
            raise ValueError(f"estado: '{estado}' não vale para {tipo}")
        texto = corpo.get("texto") or ""
        if not isinstance(texto, str):
            raise ValueError("texto: precisa ser texto")
        if len(texto) > MAX_RESPOSTA:
            raise ValueError(f"texto: no máximo {MAX_RESPOSTA} caracteres")
        opcao = corpo.get("opcao")
        anotacoes = _conferir_anotacoes(item, corpo.get("anotacoes"))
        if estado == "mudanca" and not texto.strip() and not anotacoes:
            raise ValueError("texto: obrigatório em mudanca (ou ao menos uma anotação)")
        if opcao is not None:
            if tipo != "decidir":
                raise ValueError("opcao: só em decidir")
            if opcao not in {o["id"] for o in item["opcoes"]}:
                raise ValueError(f"opcao: '{opcao}' não existe")
        if estado == "decidido" and opcao is None and not texto.strip():
            raise ValueError("opcao: escolha uma opção ou escreva um texto")
        em = _agora()
        resp = {"estado": estado, "texto": texto, "opcao": opcao, "em": em, "rodada": self.doc["rodada"]}
        if anotacoes:
            resp["anotacoes"] = anotacoes
        self.doc["respostas"][item_id] = resp
        self._escrever()
        return em

    def apagar(self, item_id: str) -> None:
        self.itens[item_id]
        self.doc["respostas"].pop(item_id, None)
        self._escrever()

    def comentario_geral(self, texto: object) -> None:
        if not isinstance(texto, str) or len(texto) > MAX_RESPOSTA:
            raise ValueError(f"texto: texto de até {MAX_RESPOSTA} caracteres")
        self.doc["comentario_geral"] = texto
        self._escrever()

    def enviar(self) -> dict:
        self.doc["enviado_em"] = _agora()
        self._escrever()
        return self.doc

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
