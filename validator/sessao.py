"""Contrato da pasta de sessão do validator (v1) e persistência das respostas.

A conferência é feita à mão, sem dependência: acumula todos os erros antes de recusar, cada um no formato
`caminho.do.campo: motivo`. O JSON Schema em schema/sessao.v1.json descreve o mesmo contrato para quem gera a pasta;
não é usado em runtime. Spec: docs/specs/2026-11-23-valida-design.md.
"""
from __future__ import annotations

import json
import os
import re
import tempfile
from datetime import datetime
from pathlib import Path

VERSAO = 1
MAX_TITULO = 120
MAX_TITULO_ITEM = 160
MAX_CONTEXTO_GRUPO = 300
MAX_CONTEXTO = 600
MAX_TEXTO_INLINE = 200_000
MAX_ARQUIVO_TEXTO = 1_000_000
MAX_RESPOSTA = 20_000
ID_RE = re.compile(r"^[a-z0-9._-]{1,64}$")
EXT_IMAGEM = {".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg"}
EXT_VIDEO = {".mp4", ".webm"}
TIPOS_EVIDENCIA = ("imagem", "antes_depois", "log", "diff", "video")
ESTADOS = ("aprovado", "mudanca", "pulado", "decidido")
SO_VALIDAR = {"aprovado", "mudanca"}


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


def _ler(pasta: Path) -> tuple[dict | None, list[str]]:
    arq = pasta / "validator.json"
    if not arq.is_file():
        return None, ["validator.json: não existe"]
    try:
        m = json.loads(arq.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        return None, [f"validator.json: JSON inválido (linha {e.lineno}, coluna {e.colno})"]
    except UnicodeDecodeError:
        return None, ["validator.json: precisa ser UTF-8"]
    if not isinstance(m, dict):
        return None, ["validator.json: precisa ser um objeto"]
    return m, []


def conferir(pasta: Path) -> list[str]:
    m, erros = _ler(Path(pasta))
    if m is None:
        return erros
    pasta = Path(pasta)
    if m.get("versao") != VERSAO:
        erros.append("versao: precisa ser 1")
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
    return {"titulo": m["titulo"], "grupos": m["grupos"], "itens": m["itens"]}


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
            self.doc = {"versao": VERSAO, "rodada": 1, "enviado_em": None, "respostas": {}}
        else:
            self.doc = {"versao": VERSAO, "rodada": int(doc.get("rodada", 0)) + 1, "enviado_em": None,
                        "respostas": doc["respostas"]}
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
        if (tipo == "decidir" and estado in SO_VALIDAR) or (tipo == "validar" and estado == "decidido"):
            raise ValueError(f"estado: '{estado}' não vale para {tipo}")
        texto = corpo.get("texto") or ""
        if not isinstance(texto, str):
            raise ValueError("texto: precisa ser texto")
        if len(texto) > MAX_RESPOSTA:
            raise ValueError(f"texto: no máximo {MAX_RESPOSTA} caracteres")
        opcao = corpo.get("opcao")
        if estado == "mudanca" and not texto.strip():
            raise ValueError("texto: obrigatório em mudanca")
        if opcao is not None:
            if tipo != "decidir":
                raise ValueError("opcao: só em decidir")
            if opcao not in {o["id"] for o in item["opcoes"]}:
                raise ValueError(f"opcao: '{opcao}' não existe")
        if estado == "decidido" and opcao is None and not texto.strip():
            raise ValueError("opcao: escolha uma opção ou escreva um texto")
        em = _agora()
        self.doc["respostas"][item_id] = {"estado": estado, "texto": texto, "opcao": opcao, "em": em,
                                          "rodada": self.doc["rodada"]}
        self._escrever()
        return em

    def apagar(self, item_id: str) -> None:
        self.itens[item_id]
        self.doc["respostas"].pop(item_id, None)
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
