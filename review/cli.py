"""review — página local para ler, anotar e aprovar a revisão de uma entrega. Uso:

    review <pasta> [--port N] [--no-open]   abre e espera o Enviar; imprime respostas.json no stdout
    review check <pasta>                    só confere a pasta (review.md, evidências e replicas.json)

Códigos: 0 enviado/ok · 1 porta ocupada · 2 pasta inválida · 130 interrompido.
Spec: docs/specs/2026-12-03-review-design.md.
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

from documento import conferir  # noqa: E402
from sessao import ErroSessao, conferir_replicas  # noqa: E402

ESPERA_PULSO = 3  # segundos: a página que ficou esperando consulta /api/pulso a cada 1,5 s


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
    print(f"review: abra {url} no navegador", file=sys.stderr)


def _check(pasta: Path) -> int:
    erros = conferir(pasta) or conferir_replicas(pasta)
    return _erros(erros) if erros else 0


def _porta_guardada(pasta: Path) -> int:
    """A porta da rodada anterior, para a página que ficou aberta achar o servidor de novo; 0 se não há."""
    try:
        porta = int((pasta / ".porta").read_text(encoding="utf-8").strip())
    except (OSError, ValueError):
        return 0
    return porta if 1024 <= porta <= 65535 else 0


def _abrir(pasta: Path, porta: int, abrir: bool) -> int:
    import server

    tentativas = [porta] if porta else [_porta_guardada(pasta), 0]  # --port é ordem; a guardada é preferência
    for i, tentativa in enumerate(tentativas):
        try:
            srv = server.criar_servidor(pasta, tentativa)
            break
        except ErroSessao as e:
            return _erros(e.erros)
        except OSError as e:
            if e.errno != errno.EADDRINUSE:
                raise
            if i == len(tentativas) - 1:
                print(f"review: porta {tentativa} ocupada", file=sys.stderr)
                return 1
    (pasta / ".porta").write_text(f"{srv.server_port}\n", encoding="utf-8")
    url = f"http://127.0.0.1:{srv.server_port}/"
    print(f"review: {url}", file=sys.stderr, flush=True)

    interrompido = threading.Event()

    def parar(*_):
        interrompido.set()
        srv.enviado.set()
        srv.pulso.set()  # solta a espera do pulso, se o sinal chegar nela

    signal.signal(signal.SIGTERM, parar)
    signal.signal(signal.SIGINT, parar)
    t = threading.Thread(target=srv.serve_forever, kwargs={"poll_interval": 0.1}, daemon=True)
    t.start()
    # Se uma página desta pasta ficou aberta esperando a versão nova, ela recarrega sozinha: não abre outra aba.
    if abrir and not srv.pulso.wait(ESPERA_PULSO):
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
        p = argparse.ArgumentParser(prog="review check")
        p.add_argument("pasta", type=Path)
        return _check(p.parse_args(argv[1:]).pasta)
    p = argparse.ArgumentParser(prog="review", description="Página local para ler, anotar e aprovar uma revisão.")
    p.add_argument("pasta", type=Path)
    p.add_argument("--port", type=int, default=0)
    p.add_argument("--no-open", action="store_true")
    a = p.parse_args(argv)
    return _abrir(a.pasta, a.port, not a.no_open)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
