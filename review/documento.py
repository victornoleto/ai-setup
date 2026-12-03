"""Leitor do review.md: front matter, título, seções e blocos.

Uma passada por linhas, em três modos: texto, bloco de código cercado e bloco `:::`. A conferência acumula todos os
erros antes de recusar. Erro de sintaxe sai como `linha N: motivo`; erro de campo, como
`secoes[i].blocos[j].campo: motivo`. Spec: docs/specs/2026-12-03-review-design.md.
"""
from __future__ import annotations

import hashlib
import re
import unicodedata
from pathlib import Path

from sessao import (EXT_IMAGEM, EXT_VIDEO, MAX_ARQUIVO_TEXTO, MAX_CONTEXTO, MAX_CONTEXTO_GRUPO, MAX_PATCH,
                    MAX_PERGUNTA, MAX_REVIEW, MAX_TITULO, MAX_TITULO_ITEM, ErroSessao, caminho_evidencia, parse_diff)

CHAVES_CABECALHO = ("repositorio", "alvo", "patch", "veredito")
# Bloco `:::nome` de evidência → (tipo no JSON, campos de arquivo com as extensões aceitas; None é arquivo de texto).
EVIDENCIAS: dict[str, tuple[str, dict[str, set[str] | None]]] = {
    "antes-depois": ("antes_depois", {"antes": EXT_IMAGEM, "depois": EXT_IMAGEM}),
    "diff": ("diff", {"arquivo": None}),
    "log": ("log", {"arquivo": None}),
    "video": ("video", {"arquivo": EXT_VIDEO}),
}
CABECALHO_RE = re.compile(r"^ {0,3}(#{1,6})(?:[ \t]+(.*))?$")
CERCA_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
BLOCO_RE = re.compile(r"^:::[ \t]*([a-z-]+)$")
IMAGEM_RE = re.compile(r"^ {0,3}!\[([^\]]*)\]\(([^)\s]+)\)$")
IMAGEM_SOLTA_RE = re.compile(r"!\[[^\]]*\]\(")
LINK_RE = re.compile(r"(?<!!)\[[^\]]*\]\((?:<([^>]*)>|([^)\s]+))")
CODIGO_INLINE_RE = re.compile(r"`[^`]*`")
LINK_CODIGO_RE = re.compile(r"^([^:]+)(?::(\d+)(?:-(\d+))?)?$")
OPCAO_RE = re.compile(r"^- \[ \] (.+)$")
GIT_RE = re.compile(r"^diff --git a/.+? b/(.+)$")


def slug(texto: str) -> str:
    """Minúsculas, sem acento, o que não é letra ou número vira `-`; até 64 caracteres. Vazio se nada sobra."""
    sem_acento = "".join(c for c in unicodedata.normalize("NFKD", texto.lower()) if not unicodedata.combining(c))
    return re.sub(r"[^a-z0-9]+", "-", sem_acento).strip("-")[:64].rstrip("-")


def _unico(base: str, usados: set[str]) -> str:
    """`base`, ou `base-2`, `base-3`… se já saiu; nunca passa de 64 caracteres."""
    candidato, n = base, 1
    while candidato in usados:
        n += 1
        candidato = base[:64 - len(f"-{n}")] + f"-{n}"
    usados.add(candidato)
    return candidato


def _evidencia(pasta: Path, rel: str, exts: set[str] | None, tipo: str,
               maximo: int = MAX_ARQUIVO_TEXTO) -> tuple[Path | None, str | None]:
    """Arquivo citado → (caminho resolvido, None) ou (None, motivo). `exts` None é arquivo de texto, com teto."""
    alvo = caminho_evidencia(pasta, rel[len("evidencias/"):]) if rel.startswith("evidencias/") else None
    if alvo is None:
        return None, "fora de evidencias/"
    if exts is not None and alvo.suffix.lower() not in exts:
        return None, f"extensão não aceita para {tipo}"
    if not alvo.is_file():
        return None, "não existe"
    if exts is None and alvo.stat().st_size > maximo:
        return None, f"acima de {maximo // 1_000_000} MB"
    return alvo, None


def _sha256(arquivo: Path) -> bytes:
    h = hashlib.sha256()
    with arquivo.open("rb") as f:  # em pedaços: a evidência pode ser um vídeo
        while pedaco := f.read(1 << 20):
            h.update(pedaco)
    return h.digest()


def _ler_patch(alvo: Path) -> dict[str, list]:
    """Patch do alvo → {caminho: hunks}, na ordem do patch.

    parse_diff só devolve arquivo com hunk de texto; binário e renomeado sem mudança saem das linhas "diff --git"."""
    texto = alvo.read_text(encoding="utf-8", errors="replace")
    hunks = {a["arquivo"]: a["hunks"] for a in parse_diff(texto)}
    nomes = [m.group(1) for linha in texto.splitlines() if (m := GIT_RE.match(linha))]
    return {n: hunks.get(n, []) for n in dict.fromkeys(nomes + list(hunks))}


def _chave_valor(linha: str) -> tuple[str, str] | None:
    chave, sep, valor = linha.partition(":")  # corte só no primeiro ":" — o valor pode ter outros
    return (chave.strip(), valor.strip()) if sep else None


class _Leitor:
    def __init__(self, pasta: Path, erros: list[str]):
        self.pasta, self.erros = pasta, erros
        self.titulo: str | None = None
        self.abertura: dict | None = None
        self.secoes: list[dict] = []
        self.atual: dict | None = None      # quem recebe os blocos: a abertura ou a seção em aberto
        self.md: list[str] = []             # linhas do bloco de texto em aberto
        self.antes_do_titulo: int | None = None
        self.links_internos: list[tuple[int, str]] = []
        self.ids_decisao: set[str] = set()

    def ler(self, linhas: list[str], inicio: int) -> None:
        cerca: tuple[str, int, list[str] | None] | None = None      # (marcador, linha, linhas se for ```diff)
        bloco: tuple[str, int, list[tuple[int, str]]] | None = None  # (nome, linha, corpo)
        for n, linha in enumerate(linhas[inicio:], inicio + 1):
            l = linha.rstrip()
            if cerca:
                m = CERCA_RE.match(l)
                if m and m.group(1)[0] == cerca[0][0] and len(m.group(1)) >= len(cerca[0]) and not m.group(2).strip():
                    if cerca[2] is None:
                        self.md.append(linha)
                    else:
                        texto = "\n".join(cerca[2])
                        self._bloco({"tipo": "diff", "texto": texto, "arquivos_diff": parse_diff(texto)})
                    cerca = None
                else:
                    (self.md if cerca[2] is None else cerca[2]).append(linha)
                continue
            cab = CABECALHO_RE.match(l)
            nivel = len(cab.group(1)) if cab else 0
            if bloco:
                if l.strip() == ":::":
                    self._fechar_bloco(*bloco)
                    bloco = None
                    continue
                if nivel not in (1, 2):
                    bloco[2].append((n, l))
                    continue
                self._sem_fechamento(bloco)  # um cabeçalho encerra o bloco esquecido aberto: o resto do texto segue lido
                bloco = None
            if cab:
                titulo = re.sub(r"(?:^|[ \t]+)#+$", "", (cab.group(2) or "").strip()).strip()
                if nivel <= 2 and not titulo:
                    self.erros.append(f"linha {n}: cabeçalho sem título")
                    continue
                if nivel == 1:
                    self._titulo(n, titulo)
                    continue
                if nivel == 2:
                    self._fechar_md()
                    self.atual = {"titulo": titulo, "de": n - 1, "blocos": [], "subtitulos": [], "arquivos": []}
                    self.secoes.append(self.atual)
                    continue
                if nivel == 3 and titulo and self.atual is not None:
                    self.atual["subtitulos"].append(titulo)
            if self.atual is None:
                if l and self.antes_do_titulo is None:
                    self.antes_do_titulo = n
                continue
            m = CERCA_RE.match(l)
            if m and not (m.group(1)[0] == "`" and "`" in m.group(2)):
                if m.group(2).split()[:1] == ["diff"]:
                    self._fechar_md()
                    cerca = (m.group(1), n, [])
                else:
                    self.md.append(linha)
                    cerca = (m.group(1), n, None)
                continue
            if l.startswith(":::"):
                if l == ":::":
                    self.erros.append(f"linha {n}: ':::' sem bloco aberto")
                    continue
                m = BLOCO_RE.match(l)
                nome = m.group(1) if m else l[3:].strip()
                if nome not in EVIDENCIAS and nome != "decidir":
                    self.erros.append(
                        f"linha {n}: bloco :::{nome} desconhecido (use antes-depois, diff, log, video ou decidir)")
                self._fechar_md()
                bloco = (nome, n, [])
                continue
            m = IMAGEM_RE.match(l)
            if m:
                self._fechar_md()
                self._bloco_evidencia("imagem", {"arquivo": m.group(2), "legenda": m.group(1)}, {"arquivo": EXT_IMAGEM})
                continue
            self.md.append(linha)
            self._conferir_texto(n, linha)
        if cerca:
            self.erros.append(f"linha {cerca[1]}: bloco de código sem fechamento")
        if bloco:
            self._sem_fechamento(bloco)
        self._fechar_md()

    def _titulo(self, n: int, titulo: str) -> None:
        if self.titulo is not None:
            self.erros.append(f"linha {n}: só um título (#) por documento")
            return
        self.titulo = titulo
        if self.secoes:
            self.erros.append(f"linha {n}: o título (#) vem antes das seções")
            return
        self.abertura = self.atual = {"blocos": [], "arquivos": []}

    def _sem_fechamento(self, bloco: tuple[str, int, list]) -> None:
        if bloco[0] in EVIDENCIAS or bloco[0] == "decidir":  # o desconhecido já foi acusado ao abrir
            self.erros.append(f"linha {bloco[1]}: bloco :::{bloco[0]} sem fechamento")

    def _onde(self) -> str:
        assert self.atual is not None
        base = "abertura" if self.atual is self.abertura else f"secoes[{len(self.secoes) - 1}]"
        return f"{base}.blocos[{len(self.atual['blocos'])}]"

    def _bloco(self, bloco: dict) -> None:
        assert self.atual is not None
        self.atual["blocos"].append(bloco)

    def _fechar_md(self) -> None:
        texto = "\n".join(self.md).strip("\n")
        self.md = []
        if texto.strip():
            self._bloco({"tipo": "md", "texto": texto})

    def _conferir_texto(self, n: int, linha: str) -> None:
        limpa = CODIGO_INLINE_RE.sub("", linha)
        if IMAGEM_SOLTA_RE.search(limpa):
            self.erros.append(f"linha {n}: imagem precisa ficar sozinha na linha, como ![legenda](evidencias/arquivo.png)")
        for m in LINK_RE.finditer(limpa):
            destino = m.group(1) if m.group(1) is not None else m.group(2)
            if re.match(r"https?://", destino):
                continue
            if destino.startswith("#"):
                self.links_internos.append((n, destino))
                continue
            c = LINK_CODIGO_RE.match(destino)
            caminho = c.group(1) if c else ""
            if (not c or caminho.startswith("/") or "\\" in caminho or ".." in caminho.split("/")
                    or (c.group(2) and not 1 <= int(c.group(2)) <= int(c.group(3) or c.group(2)))):
                self.erros.append(
                    f"linha {n}: link '{destino}' não é http(s), #seção nem caminho[:linha[-linha]] dentro do repositório")

    def _fechar_bloco(self, nome: str, inicio: int, corpo: list[tuple[int, str]]) -> None:
        if nome == "decidir":
            self._decidir(corpo)
        elif nome in EVIDENCIAS:
            tipo, arquivos = EVIDENCIAS[nome]
            campos: dict[str, str] = {}
            for n, linha in corpo:
                if not linha.strip():
                    continue
                par = _chave_valor(linha)
                if par is None:
                    self.erros.append(f"linha {n}: use chave: valor")
                elif par[0] not in arquivos and par[0] != "legenda":
                    self.erros.append(f"linha {n}: chave '{par[0]}' não vale em :::{nome}")
                else:
                    campos[par[0]] = par[1]
            self._bloco_evidencia(tipo, campos, arquivos)

    def _bloco_evidencia(self, tipo: str, campos: dict[str, str], arquivos: dict[str, set[str] | None]) -> None:
        assert self.atual is not None
        onde = self._onde()
        bloco: dict = {"tipo": tipo}
        alvo = None
        for campo, exts in arquivos.items():
            rel = campos.get(campo)
            if not rel:
                self.erros.append(f"{onde}.{campo}: obrigatório")
                continue
            alvo, motivo = _evidencia(self.pasta, rel, exts, "imagem" if exts is EXT_IMAGEM else tipo)
            if alvo is None:
                self.erros.append(f"{onde}.{campo}: {motivo}")
            else:
                self.atual["arquivos"].append(alvo)
            bloco[campo] = rel
        legenda = campos.get("legenda", "")
        if len(legenda) > MAX_TITULO:
            self.erros.append(f"{onde}.legenda: no máximo {MAX_TITULO} caracteres")
        if legenda or tipo == "imagem":
            bloco["legenda"] = legenda
        if tipo == "diff":
            bloco["arquivos_diff"] = parse_diff(alvo.read_text(encoding="utf-8", errors="replace")) if alvo else []
        self._bloco(bloco)

    def _decidir(self, corpo: list[tuple[int, str]]) -> None:
        onde = self._onde()
        pergunta: str | None = None
        contexto: list[str] = []
        opcoes: list[dict] = []
        ids: set[str] = set()
        recomendada: str | None = None
        for n, linha in corpo:
            t = linha.strip()
            m = OPCAO_RE.match(t)
            if m:
                rotulo, _, detalhe = (p.strip() for p in m.group(1).partition(" — "))
                oid = slug(rotulo) or f"opcao-{len(opcoes) + 1}"
                o = f"{onde}.opcoes[{len(opcoes)}]"
                if oid in ids:
                    self.erros.append(f"linha {n}: opção repetida ('{oid}')")
                ids.add(oid)
                if len(rotulo) > MAX_TITULO_ITEM:
                    self.erros.append(f"{o}.rotulo: no máximo {MAX_TITULO_ITEM} caracteres")
                if len(detalhe) > MAX_CONTEXTO_GRUPO:
                    self.erros.append(f"{o}.detalhe: no máximo {MAX_CONTEXTO_GRUPO} caracteres")
                opcoes.append({"id": oid, "rotulo": rotulo, **({"detalhe": detalhe} if detalhe else {})})
            elif opcoes:
                if not t:
                    continue
                if not t.lower().startswith("recomendada:"):
                    self.erros.append(f"linha {n}: depois das opções só vale 'Recomendada: <rótulo>'")
                elif recomendada is not None:
                    self.erros.append(f"linha {n}: no máximo uma 'Recomendada'")
                elif slug(t.partition(":")[2]) not in ids:
                    self.erros.append(f"linha {n}: 'Recomendada' precisa repetir o rótulo de uma opção")
                else:
                    recomendada = slug(t.partition(":")[2])
            elif pergunta is None:
                pergunta = t or None
            else:
                contexto.append(linha)
        ctx = "\n".join(contexto).strip()
        if pergunta is None:
            self.erros.append(f"{onde}.pergunta: obrigatório")
        elif len(pergunta) > MAX_PERGUNTA:
            self.erros.append(f"{onde}.pergunta: no máximo {MAX_PERGUNTA} caracteres")
        if len(ctx) > MAX_CONTEXTO:
            self.erros.append(f"{onde}.contexto: no máximo {MAX_CONTEXTO} caracteres")
        if not 2 <= len(opcoes) <= 9:
            self.erros.append(f"{onde}.opcoes: de 2 a 9 opções")
        for o in opcoes:
            if o["id"] == recomendada:
                o["recomendada"] = True
        opcoes.sort(key=lambda o: o.get("recomendada") is not True)  # sort estável: só a recomendada sobe
        dec_id = _unico(slug(pergunta or "") or f"decisao-{len(self.ids_decisao) + 1}", self.ids_decisao)
        self._bloco({"tipo": "decidir", "id": dec_id, "pergunta": pergunta or "", "contexto": ctx, "opcoes": opcoes})


def _cabecalho(pasta: Path, linhas: list[str], erros: list[str]) -> tuple[dict, int]:
    """Front matter → (cabeçalho, índice da primeira linha do corpo)."""
    cab: dict[str, str | None] = dict.fromkeys(CHAVES_CABECALHO)
    if not linhas or linhas[0].strip() != "---":
        return cab, 0
    # Sem o "---" de fechamento, o front matter acaba no primeiro cabeçalho: o corpo ainda é lido.
    fim = next((i for i in range(1, len(linhas)) if linhas[i].strip() == "---" or CABECALHO_RE.match(linhas[i])),
               len(linhas))
    if fim == len(linhas) or linhas[fim].strip() != "---":
        erros.append("linha 1: front matter sem fechamento")
        return cab, fim
    for n, linha in enumerate(linhas[1:fim], 2):
        if not linha.strip():
            continue
        par = _chave_valor(linha)
        if par is None:
            erros.append(f"linha {n}: use chave: valor")
        elif par[0] not in cab:
            erros.append(f"linha {n}: chave '{par[0]}' não vale no front matter (use {', '.join(CHAVES_CABECALHO)})")
        elif cab[par[0]] is not None:
            erros.append(f"linha {n}: chave '{par[0]}' repetida")
        else:
            cab[par[0]] = par[1] or None
    rep = cab["repositorio"]
    if rep is not None and not (rep.startswith("/") and Path(rep).is_dir()):
        erros.append("cabecalho.repositorio: precisa ser o caminho absoluto de uma pasta que existe")
    for chave, maximo in (("alvo", MAX_TITULO), ("veredito", MAX_TITULO_ITEM)):
        if len(cab[chave] or "") > maximo:
            erros.append(f"cabecalho.{chave}: no máximo {maximo} caracteres")
    return cab, fim + 1


def _ler(pasta: Path) -> tuple[dict | None, list[str]]:
    arq = pasta / "review.md"
    if not arq.is_file():
        return None, ["review.md: não existe"]
    if arq.stat().st_size > MAX_REVIEW:
        return None, ["review.md: acima de 1 MB"]
    try:
        # utf-8-sig tira o BOM; o modo texto já troca \r\n por \n.
        linhas = arq.read_text(encoding="utf-8-sig").split("\n")
    except UnicodeDecodeError:
        return None, ["review.md: precisa ser UTF-8"]
    erros: list[str] = []
    cab, inicio = _cabecalho(pasta, linhas, erros)
    patch: dict[str, list] = {}
    if cab["patch"] is not None:
        alvo, motivo = _evidencia(pasta, cab["patch"], None, "patch", MAX_PATCH)
        if alvo is None:
            erros.append(f"cabecalho.patch: {motivo}")
        else:
            patch = _ler_patch(alvo)

    leitor = _Leitor(pasta, erros)
    leitor.ler(linhas, inicio)
    if leitor.titulo is None:
        erros.append("review.md: falta o título (# …)")
    elif leitor.antes_do_titulo is not None:
        erros.append(f"linha {leitor.antes_do_titulo}: texto antes do título")
    if not leitor.secoes:
        erros.append("review.md: precisa de ao menos uma seção (## …)")

    ids = {"inicio"}  # a abertura: anotação nela cita a seção "inicio"
    secoes = []
    for i, s in enumerate(leitor.secoes):
        sid = _unico(slug(s["titulo"]) or f"secao-{i + 1}", ids)
        ate = leitor.secoes[i + 1]["de"] if i + 1 < len(leitor.secoes) else len(linhas)
        # rstrip: uma seção nova depois desta não pode mudar o hash dela pelas linhas em branco do fim
        h = hashlib.sha256("\n".join(linhas[s["de"]:ate]).rstrip().encode("utf-8"))
        for arquivo in s["arquivos"]:
            h.update(_sha256(arquivo))
        subs: set[str] = set()
        secoes.append({"id": sid, "titulo": s["titulo"], "hash": h.hexdigest(),
                       "subtitulos": [{"id": f"{sid}--{_unico(slug(t) or 'sub', subs)}", "titulo": t}
                                      for t in s["subtitulos"]],
                       "blocos": s["blocos"]})
    for n, destino in leitor.links_internos:
        if destino[1:] not in ids:
            erros.append(f"linha {n}: link '{destino}' não aponta para uma seção")

    return {
        "titulo": leitor.titulo or "",
        "cabecalho": cab,
        "abertura": leitor.abertura["blocos"] if leitor.abertura else [],
        "secoes": secoes,
        "arquivos": [{"caminho": c, "adicoes": sum(l["tipo"] == "+" for h in hunks for l in h["linhas"]),
                      "remocoes": sum(l["tipo"] == "-" for h in hunks for l in h["linhas"])}
                     for c, hunks in patch.items()],
        "patch": patch,
    }, erros


def conferir(pasta: Path) -> list[str]:
    return _ler(Path(pasta))[1]


def carregar(pasta: Path) -> dict:
    doc, erros = _ler(Path(pasta))
    if erros or doc is None:
        raise ErroSessao(erros)
    return doc
