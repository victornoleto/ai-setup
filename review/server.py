"""Servidor HTTP do review: uma pasta de sessão, só em 127.0.0.1. Molde de orq/src/orq/web/server.py.

Serve a página compilada (web/dist) com um token injetado, o documento lido do review.md, o diff de um arquivo do
patch, as evidências (só de <pasta>/evidencias) e grava as respostas. Escrita só com Host e Origin locais e o token.
Spec: docs/specs/2026-12-03-review-design.md.
"""
from __future__ import annotations

import hmac
import json
import mimetypes
import re
import secrets
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit

from documento import carregar
from sessao import Respostas, caminho_evidencia

DIST = Path(__file__).resolve().parent / "web" / "dist"
CSP = ("default-src 'self'; img-src 'self' data:; media-src 'self'; style-src 'self' 'unsafe-inline'; "
       "connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
MAX_BODY = 512_000  # uma anotação com trecho e texto longos passa de 64 kB
ROTA_RE = re.compile(r"^/api/(secoes|anotacoes|decisoes)/([^/]+)$")
NOMES = {"secoes": "seção", "anotacoes": "anotação", "decisoes": "decisão"}
META = '<meta name="review-token" content="">'
MIME_EXTRA = {".svg": "image/svg+xml", ".webp": "image/webp", ".webm": "video/webm", ".mp4": "video/mp4",
              ".log": "text/plain; charset=utf-8", ".diff": "text/plain; charset=utf-8",
              ".txt": "text/plain; charset=utf-8", ".md": "text/plain; charset=utf-8",
              ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".woff": "font/woff"}


class ReviewServer(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, pasta: Path, porta: int):
        self.pasta = Path(pasta).resolve()
        self.doc = carregar(self.pasta)
        self.respostas = Respostas(self.pasta, self.doc)
        self.respostas.abrir()
        self.token = secrets.token_urlsafe(32)  # novo a cada subida: a aba de uma rodada anterior não escreve nesta
        self.enviado = threading.Event()
        self.pulso = threading.Event()  # uma página desta pasta está aberta, esperando a versão nova
        self.trava = threading.Lock()
        super().__init__(("127.0.0.1", porta), Handler)


def criar_servidor(pasta: Path, porta: int = 0) -> ReviewServer:
    return ReviewServer(pasta, porta)


def _mime(p: Path) -> str:
    return MIME_EXTRA.get(p.suffix.lower()) or mimetypes.guess_type(p.name)[0] or "application/octet-stream"


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server: ReviewServer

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
        return hmac.compare_digest(self.headers.get("X-Review-Token", ""), self.server.token)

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
        url = urlsplit(self.path)
        caminho = url.path
        if caminho in ("/", "/index.html"):
            return self._index()
        if caminho == "/api/sessao":
            return self._sessao()
        if caminho == "/api/pulso":
            return self._pulso(parse_qs(url.query).get("pasta", [""])[0])
        if caminho == "/api/arquivo":
            return self._arquivo(parse_qs(url.query).get("caminho", [""])[0])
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
        rota = ROTA_RE.match(caminho) if metodo in ("PUT", "DELETE") else None
        if rota:
            recurso, alvo = rota.group(1), unquote(rota.group(2))
        elif (metodo, caminho) in (("POST", "/api/enviar"), ("PUT", "/api/geral")):
            recurso, alvo = caminho[len("/api/"):], ""
        else:
            return self._nao_permitido()
        if not self._escrita_ok():
            return self._erro(403, "origem ou token inválido")
        corpo = self._corpo()
        if corpo is None:
            return
        srv = self.server
        with srv.trava:
            try:
                resposta = self._aplicar(metodo, recurso, alvo, corpo)
            except KeyError:
                return self._erro(404, f"{NOMES[recurso]} '{alvo}' não existe")
            except ValueError as e:
                msg = str(e)
                return self._erro(400, msg, msg.split(":", 1)[0])
            self._json(200, resposta)
            if recurso == "enviar":
                srv.enviado.set()

    def _aplicar(self, metodo: str, recurso: str, alvo: str, corpo: dict) -> dict:
        r = self.server.respostas
        if recurso == "enviar":
            return {"ok": True, "veredito": r.enviar()["veredito"]}
        if recurso == "geral":
            r.comentario_geral(corpo.get("texto", ""))
        elif recurso == "secoes":
            if metodo == "PUT":
                return {"em": r.aprovar(alvo)}
            r.desaprovar(alvo)
        elif recurso == "anotacoes":
            if metodo == "PUT":
                return r.anotar(alvo, corpo)
            r.remover_anotacao(alvo)
        else:
            if metodo == "PUT":
                return {"em": r.decidir(alvo, corpo)}
            r.desfazer_decisao(alvo)
        return {"ok": True}

    def _index(self) -> None:
        arq = DIST / "index.html"
        if not arq.is_file():
            return self._erro(500, "web/dist/index.html não existe: cd review/web && npm run build")
        html = arq.read_text(encoding="utf-8")
        html = html.replace(META, f'<meta name="review-token" content="{self.server.token}">', 1)
        self._send(200, html.encode(), "text/html; charset=utf-8")

    def _sessao(self) -> None:
        srv = self.server
        with srv.trava:
            r, estados = srv.respostas.documento(), srv.respostas.estado_secoes()
            corpo = {"titulo": srv.doc["titulo"], "pasta": str(srv.pasta), "cabecalho": srv.doc["cabecalho"],
                     "abertura": srv.doc["abertura"],
                     "secoes": [{**s, **estados[s["id"]]} for s in srv.doc["secoes"]],
                     "arquivos": srv.doc["arquivos"], "anotacoes": r["anotacoes"], "decisoes": r["decisoes"],
                     "comentario_geral": r["comentario_geral"], "rodada": r["rodada"]}
        self._json(200, corpo)

    def _pulso(self, pasta: str) -> None:
        srv = self.server
        if pasta == str(srv.pasta):  # página de outra pasta que ficou nesta porta não conta
            srv.pulso.set()
        self._json(200, {"rodada": srv.respostas.documento()["rodada"], "pasta": str(srv.pasta)})

    def _arquivo(self, caminho: str) -> None:
        hunks = self.server.doc["patch"].get(caminho)
        if hunks is None:
            return self._erro(404, "arquivo sem alteração neste alvo")
        self._json(200, {"caminho": caminho, "hunks": hunks})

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
