"""validator — GUI local para validar o que agentes fizeram. Uso:

    validator <pasta> [--port N] [--no-open]   abre e espera o Enviar; imprime respostas.json no stdout
    validator check <pasta>                    só confere a pasta

Códigos: 0 enviado/ok · 1 porta ocupada · 2 pasta inválida · 130 interrompido. Spec: docs/specs/.
"""
from __future__ import annotations

import argparse
import errno
import json
import shutil
import signal
import subprocess
import sys
import threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from sessao import ErroSessao, conferir  # noqa: E402


def _erros(erros: list[str]) -> int:
    for e in erros:
        print(e, file=sys.stderr)
    return 2


def _abrir_navegador(url: str) -> None:
    for cmd in ("xdg-open", "open"):
        if shutil.which(cmd):
            subprocess.Popen([cmd, url], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             start_new_session=True)
            return
    print(f"validator: abra {url} no navegador", file=sys.stderr)


def _check(pasta: Path) -> int:
    erros = conferir(pasta)
    return _erros(erros) if erros else 0


def _abrir(pasta: Path, porta: int, abrir: bool) -> int:
    import server

    try:
        srv = server.criar_servidor(pasta, porta)
    except ErroSessao as e:
        return _erros(e.erros)
    except OSError as e:
        if e.errno == errno.EADDRINUSE:
            print(f"validator: porta {porta} ocupada", file=sys.stderr)
            return 1
        raise
    url = f"http://127.0.0.1:{srv.server_port}/"
    print(f"validator: {url}", file=sys.stderr, flush=True)

    interrompido = threading.Event()

    def parar(*_):
        interrompido.set()
        srv.enviado.set()

    signal.signal(signal.SIGTERM, parar)
    signal.signal(signal.SIGINT, parar)
    t = threading.Thread(target=srv.serve_forever, kwargs={"poll_interval": 0.1}, daemon=True)
    t.start()
    if abrir:
        _abrir_navegador(url)
    while not srv.enviado.wait(0.2):  # wait com timeout: o sinal chega na thread principal
        pass
    srv.shutdown()
    srv.server_close()
    if interrompido.is_set():
        return 130
    print(json.dumps(srv.respostas.documento(), ensure_ascii=False), flush=True)
    return 0


def main(argv: list[str]) -> int:
    if argv[:1] == ["check"]:
        p = argparse.ArgumentParser(prog="validator check")
        p.add_argument("pasta", type=Path)
        return _check(p.parse_args(argv[1:]).pasta)
    p = argparse.ArgumentParser(prog="validator", description="GUI local para validar o que agentes fizeram.")
    p.add_argument("pasta", type=Path)
    p.add_argument("--port", type=int, default=0)
    p.add_argument("--no-open", action="store_true")
    a = p.parse_args(argv)
    return _abrir(a.pasta, a.port, not a.no_open)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
