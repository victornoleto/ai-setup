#!/usr/bin/env python3
"""Hook do Claude Code: entrega a instrução da pasta que um comando Bash tocou e a sessão ainda não carregou.

Sozinho, o Claude Code só carrega `CLAUDE.md`/`AGENTS.md` aninhado e regra com `paths` quando o arquivo passa por Read,
Edit, Write ou um comando só de leitura (`cat`, `sed -n`). `rg`, pipe, heredoc e `sed -i` não carregam: em 45 dias, chegou
em 37 de 138 sessões que só usaram Bash (docs/instrucoes.md).

Dois eventos, um arquivo de estado por sessão em $XDG_RUNTIME_DIR:
- InstructionsLoaded anota o que o Claude Code carregou; a compactação esquece o que era de pasta.
- PostToolUse (Bash) entrega o que falta, por `additionalContext`. O Claude Code não fica sabendo: se um Read vier depois,
  ele carrega de novo (8 de 27 entregas, ~1 KB cada). Aceito.
Erro aqui sai calado: o hook nunca pode atrapalhar o comando.
"""
import functools, json, os, re, sys, tempfile

LIMITE = 9000   # a doc corta additionalContext em 10.000 caracteres
FORA = {"vendor", "node_modules", ".git"}
LEITURA = r"\s*(?:cat|head|tail|nl|sed -n)\b[^|;&<>$`\n]*"
LEITURA_SIMPLES = re.compile(rf"{LEITURA}(?:(?:;|&&|\n){LEITURA})*")   # sequência só de leituras também carrega sozinha


def caminhos(comando, cwd):
    """Caminhos citados no comando, absolutos. Só os que existem: a existência separa caminho de texto."""
    bases = [cwd]
    for alvo in re.findall(r"(?:^|[;&|(\n]\s*)cd\s+[\"']?([^\s\"';&|)]+)", comando):
        bases.append(os.path.normpath(os.path.join(bases[-1], os.path.expanduser(alvo))))
    achados = dict.fromkeys(bases[1:])
    for token in dict.fromkeys(re.findall(r"[\w@.~+%/\[\]-]+", comando)):
        if "/" in token or "." in token:
            for base in bases:
                p = os.path.normpath(os.path.join(base, os.path.expanduser(token)))
                if p not in achados and os.path.exists(p):
                    achados[p] = None
    return list(achados)


def chaves(glob):
    m = re.search(r"\{([^{}]*)\}", glob)
    return [x for op in m[1].split(",") for x in chaves(glob[:m.start()] + op + glob[m.end():])] if m else [glob]


def casa(glob, relativo):
    """Semântica de `paths`: sem barra casa em qualquer nível; `/` no começo ancora na base."""
    for g in chaves(glob):
        partes = re.split(r"(\*\*/|\*\*|\*|\?|\[[^\]]+\])", g.lstrip("/"))
        troca = {"**/": "(?:.*/)?", "**": ".*", "*": "[^/]*", "?": "[^/]"}
        corpo = "".join(troca.get(x) or (x if i % 2 else re.escape(x)) for i, x in enumerate(partes))
        if re.fullmatch(("" if "/" in g else "(?:.*/)?") + corpo, relativo):
            return True
    return False


@functools.cache
def globs(regra):
    """O campo `paths` do frontmatter: lista YAML, lista entre colchetes ou texto separado por vírgula."""
    with open(regra, errors="ignore") as f:
        m = re.match(r"---\n(.*?)\n---", f.read(4000), re.S)
    m = m and re.search(r"^paths:[ \t]*(.*(?:\n[ \t]*-.*)*)", m[1], re.M)
    if not m:
        return []
    itens = re.findall(r"^[ \t]*-[ \t]*(.+)$", m[1], re.M) or re.split(r",(?![^{]*\})", m[1].strip().strip("[]"))
    return [re.sub(r"\s+#.*$", "", x).strip().strip("\"'") for x in itens if x.strip()]


@functools.cache
def regras(pasta):
    return [os.path.join(d, n) for d, _, ns in os.walk(pasta, followlinks=True) for n in sorted(ns) if n.endswith(".md")]


def instrucoes(caminho, raiz):
    """Arquivos de instrução que valem para `caminho` e não entram na abertura da sessão."""
    if os.path.commonpath([caminho, raiz]) != raiz or FORA & set(os.path.relpath(caminho, raiz).split("/")):
        return []
    achados, pasta = [], caminho if os.path.isdir(caminho) else os.path.dirname(caminho)
    while len(pasta) >= len(raiz):
        if pasta != raiz:   # a da raiz o Claude Code já carregou
            achados += [p for p in (f"{pasta}/CLAUDE.md", f"{pasta}/AGENTS.md") if os.path.isfile(p)][:1]
        achados += com_paths(f"{pasta}/.claude/rules", pasta, caminho)
        pasta = os.path.dirname(pasta)
    config = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~/.claude")
    return com_paths(f"{config}/rules", raiz, caminho) + achados[::-1]


def com_paths(pasta, base, caminho):
    relativo = os.path.relpath(caminho, base) + ("/" if os.path.isdir(caminho) else "")
    return [r for r in regras(pasta) if any(casa(g, relativo) for g in globs(r))]


def corpo(arquivo):
    with open(arquivo, errors="ignore") as f:
        texto = re.sub(r"\A---\n.*?\n---\n", "", f.read(), flags=re.S)
    return re.sub(r"^<!--.*?-->\n?", "", texto, flags=re.S | re.M).strip()


def main():
    e = json.load(sys.stdin)
    pasta = os.path.join(os.environ.get("XDG_RUNTIME_DIR") or tempfile.gettempdir(), f"instrucao-da-pasta-{os.getuid()}")
    os.makedirs(pasta, mode=0o700, exist_ok=True)
    estado = os.path.join(pasta, re.sub(r"[^\w-]", "", f"{e['session_id']}-{e.get('agent_id', '')}"))
    linhas = open(estado).read().splitlines() if os.path.exists(estado) else []

    if e["hook_event_name"] == "InstructionsLoaded":
        if e["load_reason"] == "compact":
            with open(estado, "w") as f:
                f.writelines(x + "\n" for x in linhas if x.startswith("abertura\t"))
        tipo = "pasta" if e["load_reason"] in ("nested_traversal", "path_glob_match") else "abertura"
        with open(estado, "a") as f:
            f.write(f"{tipo}\t{os.path.realpath(e['file_path'])}\n")
        return

    if LEITURA_SIMPLES.fullmatch(e["tool_input"]["command"].strip()):
        return   # o próprio Claude Code carrega; se não carregar, o próximo comando na pasta entrega
    raiz = os.path.normpath(os.environ.get("CLAUDE_PROJECT_DIR") or e["cwd"])
    vistos, partes = {x.split("\t", 1)[1] for x in linhas}, []
    for caminho in caminhos(e["tool_input"]["command"], e["cwd"]):
        for arquivo in instrucoes(caminho, raiz):
            real = os.path.realpath(arquivo)
            if real in vistos:
                continue
            vistos.add(real)
            with open(estado, "a") as f:
                f.write(f"pasta\t{real}\n")
            texto = corpo(arquivo)
            if sum(map(len, partes)) + len(texto) > LIMITE:
                texto = "(grande demais para entregar aqui; o conteúdo está no arquivo)"
            partes.append(f"Instrução do projeto para os arquivos que este comando tocou ({arquivo}):\n\n{texto}")
    if partes:
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": "\n\n".join(partes)}}))


if __name__ == "__main__":
    try:
        main()
    except Exception:
        pass
