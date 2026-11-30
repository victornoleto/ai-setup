"""Servidor HTTP do validator: uma pasta de sessão, só em 127.0.0.1. Molde de orq/src/orq/web/server.py.

Serve a página compilada (web/dist) com um token injetado, a sessão, as evidências (só de <pasta>/evidencias) e
grava as respostas. Escrita só com Host e Origin locais e o token. Spec: docs/specs/2026-11-23-valida-design.md.
"""
from __future__ import annotations

import hmac
import json
import mimetypes
import secrets
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

from sessao import Respostas, caminho_evidencia, carregar

DIST = Path(__file__).resolve().parent / "web" / "dist"
CSP = ("default-src 'self'; img-src 'self' data:; media-src 'self'; style-src 'self' 'unsafe-inline'; "
       "connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
MAX_BODY = 512_000  # respostas com anotações (trecho + âncora) passam de 64 kB
META = '<meta name="validator-token" content="">'
MIME_EXTRA = {".svg": "image/svg+xml", ".webp": "image/webp", ".webm": "video/webm", ".mp4": "video/mp4",
              ".log": "text/plain; charset=utf-8", ".diff": "text/plain; charset=utf-8",
              ".txt": "text/plain; charset=utf-8", ".md": "text/plain; charset=utf-8",
              ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".woff": "font/woff"}


class ValidatorServer(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, pasta: Path, porta: int):
        self.pasta = Path(pasta).resolve()
        self.sessao = carregar(self.pasta)
        self.respostas = Respostas(self.pasta, self.sessao)
        self.respostas.abrir()
        self.token = secrets.token_urlsafe(32)
        self.enviado = threading.Event()
        self.trava = threading.Lock()
        super().__init__(("127.0.0.1", porta), Handler)


def criar_servidor(pasta: Path, porta: int = 0) -> ValidatorServer:
    return ValidatorServer(pasta, porta)


def _mime(p: Path) -> str:
    return MIME_EXTRA.get(p.suffix.lower()) or mimetypes.guess_type(p.name)[0] or "application/octet-stream"


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server: ValidatorServer

    def log_message(self, *args) -> None:
        pass

    # --- resposta -------------------------------------------------------------------------------------------
    def _send(self, status: int, body: bytes, content_type: str, extra: dict | None = None) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", CSP)
        self.send_header("Cache-Control", "no-store")
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def _json(self, status: int, obj) -> None:
        self._send(status, json.dumps(obj, ensure_ascii=False).encode(), "application/json; charset=utf-8")

    def _erro(self, status: int, mensagem: str, campo: str | None = None) -> None:
        corpo = {"erro": mensagem}
        if campo:
            corpo["campo"] = campo
        self._json(status, corpo)

    # --- defesas --------------------------------------------------------------------------------------------
    def _locais(self) -> tuple[str, str]:
        porta = self.server.server_port
        return f"127.0.0.1:{porta}", f"localhost:{porta}"

    def _host_ok(self) -> bool:
        return self.headers.get("Host") in self._locais()

    def _escrita_ok(self) -> bool:
        origem = self.headers.get("Origin", "")
        if origem not in tuple(f"http://{h}" for h in self._locais()):
            return False
        return hmac.compare_digest(self.headers.get("X-Validator-Token", ""), self.server.token)

    def _corpo(self) -> dict | None:
        """Lê o corpo JSON; responde e devolve None em erro."""
        try:
            n = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            n = -1
        if n < 0:
            self._erro(400, "Content-Length inválido")
            return None
        if n > MAX_BODY:
            self.close_connection = True
            self._erro(413, "corpo acima de 512 kB")
            return None
        bruto = self.rfile.read(n) if n else b"{}"
        try:
            corpo = json.loads(bruto or b"{}")
        except (json.JSONDecodeError, UnicodeDecodeError):
            self._erro(400, "JSON inválido")
            return None
        if not isinstance(corpo, dict):
            self._erro(400, "o corpo precisa ser um objeto")
            return None
        return corpo

    def _nao_permitido(self) -> None:
        self.send_response(405)
        self.send_header("Allow", "GET, PUT, DELETE, POST")
        self.send_header("Content-Length", "0")
        self.end_headers()

    # --- rotas ----------------------------------------------------------------------------------------------
    def do_GET(self) -> None:
        if not self._host_ok():
            return self._erro(403, "host não permitido")
        caminho = urlsplit(self.path).path
        if caminho in ("/", "/index.html"):
            return self._index()
        if caminho == "/api/sessao":
            return self._sessao()
        if caminho.startswith("/evidencias/"):
            return self._evidencia(unquote(caminho[len("/evidencias/"):]))
        if caminho.startswith("/assets/") or caminho == "/favicon.svg":
            return self._asset(unquote(caminho.lstrip("/")))
        self._erro(404, "não encontrado")

    def do_PUT(self) -> None:
        self._escrever("PUT")

    def do_DELETE(self) -> None:
        self._escrever("DELETE")

    def do_POST(self) -> None:
        self._escrever("POST")

    def do_PATCH(self) -> None:
        self._nao_permitido()

    def _escrever(self, metodo: str) -> None:
        if not self._host_ok():
            return self._erro(403, "host não permitido")
        caminho = urlsplit(self.path).path
        rota_resposta = caminho.startswith("/api/respostas/")
        if not ((metodo in ("PUT", "DELETE") and rota_resposta) or (metodo == "POST" and caminho == "/api/enviar")
                or (metodo == "PUT" and caminho == "/api/geral")):
            return self._nao_permitido()
        if not self._escrita_ok():
            return self._erro(403, "origem ou token inválido")
        corpo = self._corpo()
        if corpo is None:
            return
        srv = self.server
        with srv.trava:
            if metodo == "POST":
                srv.respostas.enviar()
                self._json(200, {"ok": True})
                srv.enviado.set()
                return
            if caminho == "/api/geral":
                try:
                    srv.respostas.comentario_geral(corpo.get("texto", ""))
                except ValueError as e:
                    return self._erro(400, str(e), "texto")
                return self._json(200, {"ok": True})
            item_id = unquote(caminho[len("/api/respostas/"):])
            try:
                if metodo == "DELETE":
                    srv.respostas.apagar(item_id)
                    return self._json(200, {"ok": True})
                em = srv.respostas.gravar(item_id, corpo)
            except KeyError:
                return self._erro(404, f"item '{item_id}' não existe")
            except ValueError as e:
                msg = str(e)
                return self._erro(400, msg, msg.split(":", 1)[0])
        self._json(200, {"em": em})

    def _index(self) -> None:
        arq = DIST / "index.html"
        if not arq.is_file():
            return self._erro(500, "web/dist/index.html não existe: cd validator/web && npm run build")
        html = arq.read_text(encoding="utf-8")
        html = html.replace(META, f'<meta name="validator-token" content="{self.server.token}">', 1)
        self._send(200, html.encode(), "text/html; charset=utf-8")

    def _sessao(self) -> None:
        srv = self.server
        with srv.trava:
            doc = srv.respostas.documento()
            corpo = {"titulo": srv.sessao["titulo"], "pasta": str(srv.pasta), "grupos": srv.sessao["grupos"],
                     "itens": srv.sessao["itens"], "respostas": doc["respostas"], "rodada": doc["rodada"],
                     "comentario_geral": doc.get("comentario_geral", "")}
        self._json(200, corpo)

    def _evidencia(self, rel: str) -> None:
        alvo = caminho_evidencia(self.server.pasta, rel)
        if alvo is None or not alvo.is_file():
            return self._erro(404, "evidência não encontrada")
        self._send(200, alvo.read_bytes(), _mime(alvo), {"Content-Disposition": "inline"})

    def _asset(self, rel: str) -> None:
        base = DIST.resolve()
        alvo = (base / rel).resolve()
        if base not in alvo.parents or not alvo.is_file():
            return self._erro(404, "não encontrado")
        self._send(200, alvo.read_bytes(), _mime(alvo))
