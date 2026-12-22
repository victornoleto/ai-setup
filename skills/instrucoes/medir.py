#!/usr/bin/env python3
"""Mede as instruções de um projeto nos transcripts do Claude Code. Só leitura.

    medir.py <nome|pasta|global> [--dias 30] [--mensagens ARQUIVO]
    medir.py <nome|pasta|global> [--dias 30] --conta REGEX [--conta REGEX]
    medir.py --autoteste

O nome é achado pelas pastas das sessões; worktrees irmãs (`nome-*`) e subpastas entram junto. `orq` são as sessões
sem interface (`claude -p`). `--conta` diz só em quantas sessões e comandos Bash a regex aparece, para medir uma regra
mecânica; com duas, também as sessões que têm a primeira sem a segunda (`git commit` sem `make check`). `--mensagens`
grava o que o usuário escreveu, para achar correção repetida.

O Claude Code apaga transcript com mais de `cleanupPeriodDays` (30 por padrão): um `--dias` maior não acha mais nada, e o
cabeçalho mostra o período que as sessões cobrem de fato.
"""
import argparse, collections, concurrent.futures as cf, glob, importlib.util, json, os, re, statistics, subprocess, sys, time

AQUI = os.path.dirname(os.path.realpath(__file__))
_spec = importlib.util.spec_from_file_location("pasta", f"{AQUI}/../../adapters/claude/hooks/instrucao-da-pasta.py")
pasta = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pasta)

SESSOES = os.path.expanduser("~/.claude/projects")
ESPERADO = ("instructions", "skill_listing", "mcp_instructions_delta", "nested_memory", "entrypoint", "cwd", "version",
            "model", "usage", "Bash", "Skill")
kb = lambda n: f"{n / 1000:.1f} KB"
slug = lambda p: re.sub(r"[^A-Za-z0-9]", "-", p)


def eventos(arquivo):
    with open(arquivo, errors="ignore") as f:
        for linha in f:
            # Linha de resultado de ferramenta é a maior parte do arquivo e nada aqui precisa dela.
            if '"toolUseResult"' in linha[-20000:] and '"attachment"' not in linha[:400]:
                continue
            try:
                yield json.loads(linha)
            except ValueError:
                pass


def ler(arquivo, conta):
    s = {"arquivo": arquivo, "tipo": "você", "cwd": None, "tokens": None, "peso": {}, "instrucoes": [], "lista": "",
         "mcp_texto": {}, "mcp": collections.Counter(), "skills": collections.Counter(), "carregou": set(), "tocou": {},
         "conta": [0] * len(conta), "mensagens": [], "modelo": None, "versao": None, "visto": set(), "inicio": ""}
    cache = {}
    for o in eventos(arquivo):
        s["visto"] |= {k for k in ("entrypoint", "cwd", "version") if o.get(k)}
        if str(o.get("entrypoint", "")).startswith("sdk"):
            s["tipo"] = "orq"
        s["cwd"] = s["cwd"] or o.get("cwd")
        s["versao"] = o.get("version") or s["versao"]
        s["inicio"] = s["inicio"] or (o.get("timestamp") or "")[:10]
        m = o.get("message") or {}
        a = o.get("attachment")
        if a:
            t = a.get("type")
            s["visto"].add(t)
            if s["tokens"] is None:
                s["peso"][t] = s["peso"].get(t, 0) + len(json.dumps(a, ensure_ascii=False).encode())
                if t == "instructions":
                    s["instrucoes"] = [(x["path"], len(x["content"].encode())) for x in a["files"]]
                elif t == "skill_listing" and len(a.get("content", "")) > len(s["lista"]):
                    s["lista"] = a["content"]
                elif t == "mcp_instructions_delta":
                    for b in a.get("addedBlocks", []):
                        nome = re.match(r"#+\s*(.+)", b)
                        s["mcp_texto"][nome[1] if nome else b[:30]] = len(b.encode())
            if t == "nested_memory":
                s["carregou"].add(os.path.realpath(a["path"]))
            elif t == "hook_additional_context" and "Instrução do projeto para os arquivos" in str(a.get("content")):
                s["carregou"] |= {os.path.realpath(p) for p in re.findall(r"este comando tocou \(([^)]+)\)", str(a["content"]))}
        elif o.get("type") == "assistant" and not o.get("isSidechain"):
            if m.get("model", "").startswith("claude-"):
                s["modelo"] = m["model"]
                s["visto"].add("model")
            u = m.get("usage") or {}
            if s["tokens"] is None and u:
                s["visto"].add("usage")
                s["tokens"] = sum(u.get(k) or 0 for k in ("input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"))
            for b in m.get("content") or []:
                if not isinstance(b, dict) or b.get("type") != "tool_use":
                    continue
                nome, e = b["name"], b.get("input") or {}
                s["visto"].add(nome)
                if nome == "Skill":
                    s["skills"][e.get("skill")] += 1
                elif nome.startswith("mcp__"):
                    s["mcp"][nome.split("__")[1]] += 1
                bash = nome == "Bash"
                if bash:
                    s["conta"] = [n + bool(r.search(e.get("command", ""))) for n, r in zip(s["conta"], conta)]
                if s["cwd"] and (bash or nome in ("Read", "Edit", "Write")):
                    tocados = pasta.caminhos(e.get("command", ""), o.get("cwd") or s["cwd"]) if bash else [e.get("file_path", "")]
                    for p in filter(os.path.isabs, tocados):
                        if p not in cache:
                            cache[p] = [os.path.realpath(x) for x in pasta.instrucoes(p, s["cwd"])]
                        for x in cache[p]:
                            s["tocou"][x] = s["tocou"].get(x, False) or not bash
        elif o.get("type") == "user" and not any(o.get(k) for k in ("isMeta", "isSidechain", "isCompactSummary")):
            c = m.get("content")
            c = c if isinstance(c, str) else "\n".join(b.get("text", "") for b in c or [] if isinstance(b, dict))
            if c.strip() and not c.lstrip().startswith(("<", "[Request interrupted", "Caveat:")) and "plugin sent a message" not in c:
                s["mensagens"].append((o.get("timestamp", "")[:16], c.strip()))
    return s


def usos_globais(arquivo):
    with open(arquivo, "rb") as f:
        dado = f.read()
    # Pelo id: o arquivo repete a mesma chamada em registros que não são do turno.
    return (dict(re.findall(rb'"type":"tool_use","id":"([^"]+)","name":"Skill","input":\{"skill":"([^"]+)"', dado)),
            dict(re.findall(rb'"type":"tool_use","id":"([^"]+)","name":"mcp__(.+?)__', dado)))


def recentes(filtro, dias):
    corte = time.time() - dias * 86400
    fs = [f for d in os.listdir(SESSOES) if filtro(d) for f in glob.glob(f"{glob.escape(SESSOES)}/{glob.escape(d)}/*.jsonl")]
    return sorted((f for f in fs if os.path.getmtime(f) > corte), key=os.path.getmtime, reverse=True)


def acha_raiz(alvo):
    if os.path.isdir(os.path.expanduser(alvo)):
        return os.path.realpath(os.path.expanduser(alvo))
    achados = {}
    for d in os.listdir(SESSOES):
        if d.endswith("-" + slug(alvo.lstrip("."))):
            for f in sorted(glob.glob(f"{SESSOES}/{d}/*.jsonl"), key=os.path.getmtime, reverse=True)[:1]:
                cwd = next((o["cwd"] for o in eventos(f) if o.get("cwd")), "")
                if os.path.basename(cwd).lstrip(".") == alvo.lstrip(".") and os.path.isdir(cwd):
                    achados[cwd] = os.path.getmtime(f)
    if len(achados) != 1:
        sys.exit(f"'{alvo}': " + ("nenhuma pasta com sessões; passe o caminho" if not achados else "ambíguo: " + ", ".join(sorted(achados))))
    return next(iter(achados))


def arquivos(raiz):
    """Instruções versionadas ou locais: tamanho, preenchimento de tabela, linha que o Read corta e caminho que não existe."""
    git = lambda *x: subprocess.run(["git", "-C", raiz, "ls-files", "--exclude-standard", *x], capture_output=True, text=True).stdout.splitlines()
    todos = git("-co")
    sufixos = {f[i:] for f in todos for i in [0, *(m.end() for m in re.finditer("/", f))]}   # o texto cita `core/x.ts`, não a raiz
    fs = [f for f in todos if re.search(r"(^|/)(CLAUDE|AGENTS|GLOBAL|DESIGN|PRODUCT|SKILL)(\.local)?\.md$|^\.(ai|claude)/|/\.claude/", f)]
    fora = {f for f in git("-oi", "--", ".claude", ".ai", "CLAUDE.md", "CLAUDE.local.md", "AGENTS.md")   # ignorado pelo git também carrega
            if re.search(r"^[^/]+\.md$|^\.claude/(rules|commands|agents)/.*\.md$|/SKILL\.md$", f)}
    for f in dict.fromkeys(fs + sorted(fora)):
        if not os.path.isfile(f"{raiz}/{f}") or os.path.islink(f"{raiz}/{f}"):
            continue
        texto = open(f"{raiz}/{f}", errors="ignore").read()
        enxuto = re.sub(r" {2,}", " ", re.sub(r"-{4,}", "---", texto))
        citados = set(re.findall(r"`([\w@.-]+(?:/[\w@.-]+)+\.\w{1,5})`|\]\(([^)#:\s]+\.\w{1,5})[)#]", texto))
        some = sorted(c for c in {a or b for a, b in citados} if c not in sufixos
                      and not any(os.path.exists(os.path.join(b, c)) for b in (os.path.dirname(f"{raiz}/{f}"), raiz)))
        yield f + " (fora do git)" * (f in fora), len(texto.encode()), 100 - 100 * len(enxuto) // max(len(texto), 1), sum(len(x) > 2000 for x in texto.splitlines()), some


def autoteste():
    vistos, fs = set(), recentes(lambda d: True, 30)[:400]
    with cf.ProcessPoolExecutor() as ex:
        for s in ex.map(ler, fs, [[]] * len(fs), chunksize=8):
            vistos |= s["visto"]
    faltam = [x for x in ESPERADO if x not in vistos]
    print(f"{len(fs)} sessões; " + ("FALHA: o formato mudou, sem sinal de " + ", ".join(faltam) if faltam else "ok: todo campo usado ainda existe"))
    return bool(faltam)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("projeto", nargs="?")
    ap.add_argument("--dias", type=int, default=30)
    ap.add_argument("--conta", type=re.compile, action="append", default=[])
    ap.add_argument("--mensagens")
    ap.add_argument("--autoteste", action="store_true")
    a = ap.parse_args()
    if a.autoteste:
        return autoteste()
    if not a.projeto:
        ap.error("diga o projeto")
    raiz = None if a.projeto == "global" else acha_raiz(a.projeto)
    fs = recentes(lambda d: raiz is None or d == slug(raiz) or d.startswith(slug(raiz) + "-"), a.dias)
    if not fs:
        sys.exit(f"nenhuma sessão em {a.dias} dias")
    with cf.ProcessPoolExecutor() as ex:
        ss = [s for s in ex.map(ler, fs, [a.conta] * len(fs), chunksize=4) if s["tokens"]]   # sem resposta do modelo não é sessão
        tipos = {t: [s for s in ss if s["tipo"] == t] for t in ("você", "orq")}
        if a.conta:
            for t, xs in tipos.items():
                print(f"{t}, {len(xs)} sessões")
                for i, r in enumerate(a.conta):
                    print(f"  {sum(s['conta'][i] for s in xs):5} comandos em {sum(s['conta'][i] > 0 for s in xs):4} sessões  {r.pattern}")
                if len(a.conta) > 1:
                    print(f"  com a primeira e sem a segunda: {sum(s['conta'][0] > 0 == s['conta'][1] for s in xs)}")
            return
        todas = list(ex.map(usos_globais, recentes(lambda d: True, a.dias), chunksize=8))
    if not ss:
        sys.exit("nenhuma sessão com resposta do modelo")
    versao = max((s["versao"] for s in ss if s["versao"]), key=lambda v: [int(x) for x in v.split(".")])
    print(f"# {a.projeto} — {raiz or 'todos os projetos'}\nDesde {min(s['inicio'] for s in ss if s['inicio'])}: {len(tipos['você'])} sessões suas, {len(tipos['orq'])} do orq. "
          f"Claude Code {versao}, modelos: {', '.join(sorted({s['modelo'] for s in ss if s['modelo']}))}")

    print("\n## Abertura da sessão (a completa mais recente de cada tipo)")
    for t, xs in tipos.items():
        s = next((s for s in xs if s["tokens"] and s["instrucoes"] and s["lista"]), None)
        if s:
            med = statistics.median([x["tokens"] for x in xs if x["tokens"]][:20])
            print(f"{t}: {s['tokens']} tokens no 1º turno (mediana das últimas 20: {med:.0f}), em {s['cwd']}")
            print("  " + ", ".join(f"{k} {kb(v)}" for k, v in sorted(s["peso"].items(), key=lambda x: -x[1])[:9]))
    s = next((s for s in ss if s["instrucoes"]), ss[0])
    print(f"instruções: {kb(sum(n for _, n in s['instrucoes']))}")
    for p, n in sorted(s["instrucoes"], key=lambda x: -x[1]):
        print(f"  {n:6} {p.replace(os.path.expanduser('~'), '~')}")

    usos, chamadas = (collections.Counter(nome.decode() for nome in {i: n for t in todas for i, n in t[k].items()}.values()) for k in (0, 1))
    aqui = sum((s["skills"] for s in ss), collections.Counter())
    lista = next((s["lista"] for s in ss if s["lista"]), "")
    itens = [(re.match(r"- (.+?): ", i + " "), len(i.encode())) for i in re.split(r"\n(?=- )", lista)]
    itens = [(m[1], n) for m, n in itens if m]
    parado = [n for nome, n in itens if not usos[nome]]
    print(f"\n## Skills na lista: {len(itens)}, {kb(len(lista.encode()))} por sessão; sem uso em lugar nenhum: {len(parado)}, "
          f"{kb(sum(parado))} (bytes, usos aqui, usos em tudo)")
    for nome, n in sorted(itens, key=lambda x: (usos[x[0]] > 0, -x[1])):
        print(f"  {n:5} {aqui[nome]:4} {usos[nome]:4}  {nome}")
    print("\n## MCP (bytes de instrução, chamadas em tudo)")
    textos = next((s["mcp_texto"] for s in ss if s["mcp_texto"]), {})
    for nome in sorted(set(textos) | set(chamadas), key=lambda x: -textos.get(x, 0)):
        print(f"  {textos.get(nome, 0):5} {chamadas[re.sub(r'[^A-Za-z0-9_-]', '_', nome)] if nome in textos else chamadas[nome]:5}  {nome}")

    print("\n## Instrução de pasta: carregou / deveria (com Read/Edit | só Bash)")
    placar = collections.defaultdict(lambda: [0, 0, 0, 0])
    for s in ss:
        for x, ferramenta in s["tocou"].items():
            if x not in {os.path.realpath(p) for p, _ in s["instrucoes"]}:
                c = placar[x.replace(s["cwd"], ".")]
                c[0 if ferramenta else 2] += x in s["carregou"]
                c[1 if ferramenta else 3] += 1
    for x, (a1, b1, a2, b2) in sorted(placar.items(), key=lambda x: -x[1][3])[:20]:
        print(f"  {a1}/{b1} | {a2}/{b2}  {x}")

    print("\n## Arquivos de instrução (bytes, % de preenchimento, linhas acima de 2.000 caracteres, caminho citado que não existe)")
    for r in [raiz] if raiz else [os.path.realpath(f"{AQUI}/../.."), os.path.realpath(f"{AQUI}/../../sync")]:
        for f, n, vazio, cortadas, some in sorted(arquivos(r), key=lambda x: -x[1]):
            print(f"  {n:6} {f'{vazio}%' if vazio > 10 else '':>4}  {f}" + (f"  ⚠ {cortadas} linhas cortadas" if cortadas else "")
                  + (f"  ⚠ {len(some)}: {', '.join(some[:4])}" if some else ""))
    if a.mensagens:
        with open(a.mensagens, "w") as f:
            for q, p, c in sorted((q, os.path.basename(s["cwd"] or ""), c) for s in tipos["você"] for q, c in s["mensagens"]):
                f.write(f"[{q} {p}] {' '.join(c.split())[:1200]}\n\n")
        print(f"\nmensagens: {a.mensagens}")


if __name__ == "__main__":
    sys.exit(main())
