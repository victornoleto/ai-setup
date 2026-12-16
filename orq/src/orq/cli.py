"""orq — fila de tarefas para agentes de código. Documentação: ~/.ai-setup/docs/orq.md"""
from __future__ import annotations

import argparse
import asyncio
import os
import signal
import subprocess
import sys
import tempfile
from datetime import datetime
from pathlib import Path

from . import config
from .engine import Engine, Task
from .harness import base as harness_base
from .harness.base import kill_all
from . import journal
from .store import RunStore, queue_label, register_run, registered_runs

USAGE = """\
Uso:
  orq new <pasta> [--repo DIR]   cria <pasta>/orq/ e abre o wizard (sessão interativa com a skill orq-setup)
  orq check <pasta>              confere a fila antes de rodar
  orq run <pasta> [--repo DIR] [--account N] [--run-dir DIR] [--next N] [--new] [--headless] [--gui]
  orq runs [-n 10]               as últimas execuções: estado, tarefas feitas/total, fila e run dir
  orq resume [run-dir] [--account N] [--retry NN-tarefa]... [--next N] [--headless] [--gui]
  orq web [--port N] [--no-open] a interface web (todas as execuções), só em 127.0.0.1
  orq attach [run-dir]           reabre o painel (q desanexa; a execução continua)
  orq status [run-dir]           tarefas, custo e a pergunta aberta, com o comando que a responde
  orq review [run-dir]           o que conferir em cada tarefa: commits, como validar, pendências, diff
  orq send [run-dir] "/add …" | "/skip NN" | "/note …" | "/decision qid opção" | "/pause" | "/resume" | "/stop"
  orq decide "<pergunta>" --option id="rótulo: detalhe" --option id="…" [--context "…"] [--repo DIR]
  orq notify setup | test         ntfy no celular: cria o tópico (~/.config/orq/notify.toml) / manda um teste
  orq selftest

Sem --headless (e num terminal), o motor roda em segundo plano e o painel abre no terminal; --gui abre a interface
web no navegador. --next N executa só as próximas N tarefas e para; orq resume continua (com ou sem --next).
orq run de uma fila cuja última execução não terminou continua essa execução; --new (ou --run-dir) começa do zero.
Sem run dir, attach/status/send usam a execução mais recente que está rodando (ou a última); resume e review, a última.
<pasta>: a pasta da atividade (com orq/ dentro) ou a própria fila (NN-nome.md + orq.toml ou queue.conf).
"""


def die(msg: str) -> None:
    print(f"orq: {msg}", file=sys.stderr)
    raise SystemExit(1)


def load_cfg(queue_dir: Path, args) -> config.Config:
    try:
        return config.load(queue_dir, flags={"account": getattr(args, "account", None), "repo": getattr(args, "repo", None)})
    except config.ConfigError as e:
        die(str(e))


def load_run_cfg(store: RunStore, args) -> config.Config:
    q = Path(store.top("queue"))
    raw = store.top("config")
    if raw:
        if getattr(args, "account", None):
            raw = config.deep_merge(raw, {"accounts": {"claude": {"default": str(args.account)}}})
        return config.from_raw(raw, q)
    # Runs anteriores ao snapshot: ao menos preserve o repo registrado no início.
    initial = next((e for e in store.events() if e["type"] == "run_start"), {})
    return config.load(q, flags={"repo": initial.get("repo"),
                                 "account": getattr(args, "account", None) or store.top("account")})


def run_engine(cfg: config.Config, store: RunStore, retries=(), resumed=False, next_n: int | None = None) -> int:
    """O motor em primeiro plano: roda a fila até o fim ou até um sinal."""
    async def main() -> int:
        eng = Engine(cfg, store)
        eng.budget = next_n
        task = asyncio.current_task()
        loop = asyncio.get_running_loop()
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):  # SIGHUP: terminal fechado com o motor em primeiro plano
            loop.add_signal_handler(sig, task.cancel)
        try:
            return 0 if await eng.run() else 1
        except asyncio.CancelledError:
            kill_all()
            store.notice("interrupted", f"Execução interrompida (sinal). Continue com: orq resume {store.dir}")
            return 130

    try:
        with store.engine_lock(cfg.repos):
            known = {p.stem for p in cfg.queue_dir.glob("[0-9]*.md") if p.is_file()}
            if any(tid not in known for tid in retries):
                die("--retry exige o nome exato de uma tarefa existente")
            for tid in dict.fromkeys(retries):
                d = store.dir / tid
                archive = f"{tid}.tentativa-{datetime.now():%Y%m%d%H%M%S%f}"
                if d.exists():
                    d.rename(store.dir / archive)
                store.drop_task(tid)
                if (store.top("open_ask") or {}).get("task") == tid:
                    store.set_top("open_ask", None)
                store.set_top("active_calls", {k: v for k, v in store.top("active_calls", {}).items()
                                               if not k.startswith(tid + ":")})
                store.event("notice", {"kind": "retry", "task": tid, "archive": archive,
                                       "text": f"Tarefa {tid} recomeça do zero (orq resume --retry)."})
            store.set_top("config", cfg.raw)
            if resumed:
                register_run(store.dir, Path(store.top("queue")))  # sobe na lista do orq runs
                store.set_top("control", {"paused": False, "stop": False})
                store.event("run_resume")
            store.pid_path.write_text(str(os.getpid()))
            harness_base.children_dir = store.dir / "children"
            harness_base.children_dir.mkdir(exist_ok=True)
            orphans = harness_base.kill_orphans(harness_base.children_dir)
            if orphans:
                store.notice("orphans", f"{orphans} processo(s) de harness de um motor anterior ainda rodavam e foram "
                                        "encerrados: confira `git status` no repositório.")
            try:
                return asyncio.run(main())
            finally:
                store.pid_path.unlink(missing_ok=True)
    except (RuntimeError, config.ConfigError) as exc:
        die(str(exc))


def engine_flags(args) -> list[str]:
    out = []
    for k in ("account", "repo", "next"):
        if getattr(args, k, None):
            out += [f"--{k}", str(getattr(args, k))]
    for tid in getattr(args, "retry", None) or []:
        out += ["--retry", tid]
    if getattr(args, "cmd", None) == "resume":
        out += ["--resumed"]
    return out


def start(store: RunStore, cfg: config.Config, args) -> int:
    """Headless: o motor em primeiro plano. Senão: motor desanexado + painel."""
    if args.headless or not sys.stdout.isatty():
        store.echo = True
        return run_engine(cfg, store, getattr(args, "retry", None) or [], getattr(args, "cmd", None) == "resume",
                          getattr(args, "next", None))
    import time
    with open(store.dir / "engine.out", "a") as out:
        subprocess.Popen([sys.executable, "-m", "orq.cli", "_engine", str(store.dir), *engine_flags(args)],
                         start_new_session=True, stdin=subprocess.DEVNULL, stdout=out, stderr=out)
    for _ in range(50):
        if store.engine_alive():
            break
        time.sleep(0.1)
    else:
        ended = any(e["type"] == "run_end" or (e["type"] == "notice" and e.get("kind") in ("stopped", "interrupted"))
                    for e in store.events())
        if not ended:  # morreu ao subir (configuração, regras…): o erro está no engine.out, não no painel
            tail = (store.dir / "engine.out").read_text(errors="replace").strip().splitlines()[-8:]
            die("o motor não subiu" + (":\n  " + "\n  ".join(tail) if tail else f" (ver {store.dir / 'engine.out'})"))
    if getattr(args, "gui", False):
        return open_web(store)
    return attach(store)


# --- web ---------------------------------------------------------------------------------------------------------
def web_state_file() -> Path:
    return Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local" / "state") / "orq" / "web.json"


def web_alive(port: int) -> bool:
    import urllib.request
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/ping", timeout=1) as r:
            return r.status == 200
    except OSError:
        return False


def ensure_web() -> int:
    """A porta do servidor web: o que já está de pé ou um novo, desanexado (um só para todas as execuções)."""
    import json
    import time
    from .web.server import DEFAULT_PORT
    try:
        port = int(json.loads(web_state_file().read_text())["port"])
    except (OSError, ValueError, KeyError):
        port = DEFAULT_PORT
    if web_alive(port):
        return port
    subprocess.Popen([sys.executable, "-m", "orq.cli", "web", "--no-open", f"--port={port}"], start_new_session=True,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(50):
        if web_alive(port):
            return port
        time.sleep(0.1)
    die(f"o servidor web não subiu na porta {port} (rode `orq web` para ver o erro)")


def open_web(store: RunStore | None) -> int:
    import webbrowser
    from .web.view import run_id
    url = f"http://127.0.0.1:{ensure_web()}/" + (f"run/{run_id(store.dir)}" if store else "")
    print(f"orq web: {url}")
    if store:
        print(f"O motor segue em segundo plano. Painel no terminal: orq attach {store.dir}")
    webbrowser.open(url)
    return 0


def cmd_web(args) -> int:
    import json
    from .web.server import serve
    if args.no_open is False and web_alive(args.port):
        return open_web(None)  # já há um servidor: só abre a aba
    try:
        srv = serve(args.port)
    except OSError as exc:
        die(f"porta {args.port} ocupada ({exc}): use --port")
    web_state_file().parent.mkdir(parents=True, exist_ok=True)
    web_state_file().write_text(json.dumps({"port": args.port, "pid": os.getpid()}))
    url = f"http://127.0.0.1:{args.port}/"
    print(f"orq web: {url}", flush=True)
    if not args.no_open:
        import webbrowser
        webbrowser.open(url)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        srv.server_close()
    return 0


def attach(store: RunStore) -> int:
    from .tui.app import run_tui
    run_tui(store.dir)
    if store.engine_alive():
        print(f"O motor segue em segundo plano. Reabra com: orq attach {store.dir}")
    else:
        print(f"Motor parado. journal: {store.journal_path}")
    return 0


def pick_run(arg: str | None, prefer_alive: bool = True) -> RunStore:
    """O run dir informado ou, sem ele, o mais recente do registro (o que estiver rodando, se preferido)."""
    if arg:
        store = RunStore(Path(arg))
        if not store.exists():
            die(f"não é um run dir: {arg}")
        return store
    runs = registered_runs()
    if not runs:
        die("nenhuma execução registrada: informe o run dir (orq runs lista as conhecidas)")
    alive = [r for r in runs if RunStore(Path(r["run"])).engine_alive()] if prefer_alive else []
    chosen = (alive or runs)[0]["run"]
    print(f"orq: {chosen}", file=sys.stderr)
    return RunStore(Path(chosen))


def run_state(store: RunStore) -> str:
    if store.engine_alive():
        return "esperando você" if store.top("open_ask") else "rodando"
    if any(e["type"] == "run_end" for e in journal.current_events(store.events())):
        return "terminou"
    return "parada"  # interrompida ou /stop: orq resume continua


def cmd_runs(args) -> int:
    runs = registered_runs(args.limit)
    if not runs:
        print("nenhuma execução registrada")
        return 0
    print(f"{'estado':<15} {'feitas':>6}  {'fila':<28} run dir")
    for r in runs:
        store = RunStore(Path(r["run"]))
        q = Path(store.top("queue") or r["queue"])
        done = sum(1 for t in store.state()["tasks"].values() if t.get("result"))
        total = len(list(q.glob("[0-9]*.md")))
        print(f"{run_state(store):<15} {f'{done}/{total}':>6}  {queue_label(q)[:28]:<28} {r['run']}")
    return 0


def cmd_attach(args) -> int:
    return attach(pick_run(args.run_dir))


def cmd_engine(args) -> int:
    """Interno: o motor desanexado que o `orq run` sobe."""
    store = RunStore(Path(args.run_dir))
    return run_engine(load_run_cfg(store, args), store, args.retry or [], args.resumed, getattr(args, "next", None))


def check_next(args) -> None:
    if getattr(args, "next", None) is not None and args.next < 1:
        die("--next exige um número a partir de 1")


def cmd_run(args) -> int:
    check_next(args)
    if not Path(args.queue).is_dir():
        die("informe a pasta da fila")
    queue_dir = config.resolve_queue_dir(args.queue)
    cfg = load_cfg(queue_dir, args)
    try:
        cfg.rules_text()  # falha aqui, antes de criar o run dir
        for task in cfg.get("tasks", default={}):
            cfg.task_config(task).rules_text()
    except config.ConfigError as e:
        die(str(e))
    if not args.new and not args.run_dir:
        prev = last_run_of(queue_dir)
        if prev and run_state(prev) != "terminou":
            if prev.engine_alive():
                die(f"esta fila já está rodando; use orq attach {prev.dir}")
            done = sum(1 for t in prev.state()["tasks"].values() if t.get("result"))
            print(f"orq: continuando {prev.dir} ({done} tarefa(s) feita(s)); --new começa do zero", file=sys.stderr)
            args.cmd = "resume"
            return start(prev, load_run_cfg(prev, args), args)
    run_dir = Path(args.run_dir) if args.run_dir else queue_dir / "runs" / datetime.now().strftime("%Y-%m-%d-%H%M")
    store = RunStore(run_dir)
    try:
        store.create(queue_dir, str(cfg.get("accounts", "claude", "default")))
    except FileExistsError as e:
        die(str(e))
    Engine(cfg, store).start_event()
    store.log(f"run dir: {store.dir}")
    return start(store, cfg, args)


def last_run_of(queue_dir: Path) -> RunStore | None:
    """A execução mais recente (criada ou retomada) desta fila, pelo registro."""
    q = queue_dir.resolve()
    for r in registered_runs(500):
        store = RunStore(Path(r["run"]))
        if Path(store.top("queue") or r["queue"]).resolve() == q:
            return store
    return None


def cmd_resume(args) -> int:
    check_next(args)
    store = pick_run(args.run_dir, prefer_alive=False)
    if store.engine_alive():
        die(f"o motor desta execução ainda está rodando; use orq attach {store.dir}")
    cfg = load_run_cfg(store, args)
    return start(store, cfg, args)


def task_status_rows(store: RunStore, queue_dir: Path) -> list[tuple[str, str, str]]:
    tasks = store.state()["tasks"]
    rows = []
    for f in sorted(queue_dir.glob("[0-9]*.md")):
        st = tasks.get(f.stem, {})
        res = st.get("result") or (f"em andamento: {st.get('phase')}" if st.get("phase") else "pendente")
        rows.append((f.stem, res, f"ciclo {st['cycle']}" if st.get("cycle") else ""))
    return rows


def cmd_status(args) -> int:
    store = pick_run(args.run_dir)
    rows = task_status_rows(store, Path(store.top("queue")))
    w = max((len(r[0]) for r in rows), default=0)
    for tid, res, cyc in rows:
        print(f"{tid:<{w}}  {res:<28}  {cyc}")
    print(f"motor: {'rodando' if store.engine_alive() else 'parado'} · custo US$ {store.cost():.2f}"
          + (" (parcial: há tentativas com custo não informado)" if store.unknown_costs() else ""))
    print(f"journal: {store.journal_path}")
    ask = store.top("open_ask")
    if ask:
        print(f"\nPERGUNTA ABERTA ({ask['task']}): {ask['question']}")
        if ask.get("diagnosis"):
            print(f"  {ask['diagnosis']}")
        for i, o in enumerate(ask.get("options") or [], 1):
            print(f"  {i}. {o['label']}" + (" (recomendada)" if o["id"] == ask.get("recommended") else ""))
        rec = next((i for i, o in enumerate(ask.get("options") or [], 1) if o["id"] == ask.get("recommended")), 1)
        print(f'responda (troque o número se quiser outra opção): orq send {store.dir} "/answer {ask["id"]} {rec}"')
    return 0


def cmd_review(args) -> int:
    store = pick_run(args.run_dir, prefer_alive=False)
    print(journal.render_review(store.events()), end="")
    print(f"journal: {store.journal_path}")
    return 0


def cmd_send(args) -> int:
    import time
    if len(args.args) > 2:
        die('uso: orq send [run-dir] "/comando …" (o comando entre aspas)')
    run_dir, text = (args.args if len(args.args) == 2 else (None, args.args[0]))
    store = pick_run(run_dir)
    cmd = store.send(text, source="orq send")
    if not store.engine_alive():
        print("motor parado: o comando fica na caixa de entrada e vale no próximo orq resume")
        return 0
    for _ in range(50):
        ack = next((e for e in store.events() if e["type"] == "control_ack" and e.get("id") == cmd["id"]), None)
        if ack:
            print(("ok: " if ack["ok"] else "recusado: ") + ack["result"])
            return 0 if ack["ok"] else 1
        time.sleep(0.1)
    print("enviado; o motor ainda não respondeu (ver a timeline)")
    return 0


def cmd_decide(args) -> int:
    if not args.question or len(args.option) < 2:
        die('uso: orq decide "<pergunta>" --option a="…" --option b="…"')
    cfg = load_cfg(Path.cwd(), args)
    store = RunStore(Path(tempfile.mkdtemp(prefix="orq-decide-")))
    store.create(Path.cwd(), str(cfg.get("accounts", "claude", "default")), register=False)
    options = []
    for o in args.option:
        oid, _, rest = o.partition("=")
        options.append({"id": oid, "label": rest.split(":")[0], "detail": rest})
    q = {"id": "decide", "question": args.question, "context": args.context or "(sem contexto)", "options": options}
    eng = Engine(cfg, store)
    eng.rules = "(nenhuma)"
    d = store.dir / "decide"
    d.mkdir()
    t = Task(id="decide", file=d, dir=d, text="(decisão avulsa)", plan_file=Path("(nenhum)"), decisions_file=d / "decisions.md")
    r = cfg.roles
    store.event("run_start", {"queue": "decide", "repo": str(cfg.repo), "account": r["voter"].account, "planner": "-",
                              "executor": "-", "voter": r["voter"].label(), "tiebreak": r["tiebreak"].label(),
                              "voters": cfg.voters, "max_cycles": 0})
    from . import council
    ans = asyncio.run(council.decide(eng, t, "linha de comando", q))
    print(ans or "o conselho não decidiu")
    print(f"detalhes: {store.journal_path}", file=sys.stderr)
    return 0 if ans else 1


def cmd_new(args) -> int:
    from . import wizard
    try:
        return wizard.new(Path(args.activity), args.repo)
    except config.ConfigError as e:
        die(str(e))


def cmd_check(args) -> int:
    from . import wizard
    if not Path(args.path).is_dir():
        die(f"pasta não existe: {args.path}")
    return wizard.check(Path(args.path))


def cmd_notify(args) -> int:
    from . import notify
    if args.action == "setup":
        cfg = notify.setup()
        print(f"tópico: {cfg['topic']} (servidor {cfg['server']})\n"
              "No app ntfy: + Subscribe to topic → cole o tópico (no Android, ligue Instant delivery).\n"
              f"Configuração em {notify.CONFIG}. Uma notificação de teste foi enviada.")
        return 0
    cfg = notify.load()
    if not cfg:
        die(f"sem {notify.CONFIG}: rode `orq notify setup`")
    ok = notify.publish(cfg, "orq · teste", "Notificação de teste do orq.")
    print("enviada" if ok else "falhou (confira a rede)")
    return 0 if ok else 1


def cmd_selftest(args) -> int:
    import subprocess
    return subprocess.call([sys.executable, "-m", "pytest", "-q", str(config.ORQ_HOME / "tests")])


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(prog="orq", usage=USAGE, add_help=False)
    sub = p.add_subparsers(dest="cmd")
    r = sub.add_parser("run")
    r.add_argument("queue")
    r.add_argument("--repo")
    r.add_argument("--account")
    r.add_argument("--run-dir")
    r.add_argument("--headless", action="store_true")
    r.add_argument("--gui", action="store_true")
    r.add_argument("--next", type=int)
    r.add_argument("--new", action="store_true")
    rn = sub.add_parser("runs")
    rn.add_argument("-n", "--limit", type=int, default=10)
    rs = sub.add_parser("resume")
    rs.add_argument("run_dir", nargs="?")
    rs.add_argument("--account")
    rs.add_argument("--retry", action="append")
    rs.add_argument("--headless", action="store_true")
    rs.add_argument("--gui", action="store_true")
    rs.add_argument("--next", type=int)
    wb = sub.add_parser("web")
    wb.add_argument("--port", type=int, default=49390)
    wb.add_argument("--no-open", action="store_true")
    at = sub.add_parser("attach")
    at.add_argument("run_dir", nargs="?")
    en = sub.add_parser("_engine")
    en.add_argument("run_dir")
    en.add_argument("--account")
    en.add_argument("--repo")
    en.add_argument("--retry", action="append")
    en.add_argument("--resumed", action="store_true")
    en.add_argument("--next", type=int)
    st = sub.add_parser("status")
    st.add_argument("run_dir", nargs="?")
    rv = sub.add_parser("review")
    rv.add_argument("run_dir", nargs="?")
    d = sub.add_parser("decide")
    d.add_argument("question")
    d.add_argument("--option", action="append", default=[])
    d.add_argument("--context")
    d.add_argument("--repo")
    d.add_argument("--account")
    se = sub.add_parser("send")
    se.add_argument("args", nargs="+", metavar="[run-dir] texto")
    nw = sub.add_parser("new")
    nw.add_argument("activity")
    nw.add_argument("--repo")
    ck = sub.add_parser("check")
    ck.add_argument("path")
    nt = sub.add_parser("notify")
    nt.add_argument("action", choices=["setup", "test"])
    sub.add_parser("selftest")
    args = p.parse_args(argv)
    handlers = {"run": cmd_run, "runs": cmd_runs, "resume": cmd_resume, "status": cmd_status, "review": cmd_review, "web": cmd_web, "send": cmd_send, "attach": cmd_attach, "_engine": cmd_engine, "decide": cmd_decide, "new": cmd_new, "check": cmd_check, "notify": cmd_notify,
                "selftest": cmd_selftest}
    if args.cmd not in handlers:
        print(USAGE, end="")
        return 0 if args.cmd is None else 1
    return handlers[args.cmd](args) or 0


if __name__ == "__main__":
    sys.exit(main())
