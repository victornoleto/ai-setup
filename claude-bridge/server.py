"""claude-bridge: /v1/chat/completions no formato OpenAI, respondido pelo `claude -p` da assinatura.

Existe para o servidor ai-memory (provider `openai-compat`) consolidar e reordenar usando o Claude Code
logado nesta máquina em vez de uma chave paga. Doc: docs/claude-bridge.md.

Só stdlib. Cada requisição vira um processo `claude -p` isolado (--safe-mode: sem CLAUDE.md, hooks,
MCP nem plugins), para a chamada não ser capturada pelo próprio ai-memory.
"""

import hmac
import json
import os
import subprocess
import sys
import threading
import time
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

BIND = os.environ.get("CLAUDE_BRIDGE_BIND", "172.17.0.1:49375")
TOKEN_FILE = Path(os.environ.get("CLAUDE_BRIDGE_TOKEN_FILE", Path.home() / ".config/claude-bridge/token"))
CLAUDE = os.environ.get("CLAUDE_BRIDGE_CLAUDE", "claude")
TIMEOUT = int(os.environ.get("CLAUDE_BRIDGE_TIMEOUT", "300"))
# Teto de processos `claude` simultâneos: o reranker faz uma chamada por busca.
SLOTS = threading.BoundedSemaphore(int(os.environ.get("CLAUDE_BRIDGE_CONCURRENCY", "2")))
MAX_BODY = 8 * 1024 * 1024
WORKDIR = Path.home() / ".cache/claude-bridge"


def cli_model(requested):
    """`anthropic/claude-haiku-5.5` → `haiku`; o que não for família conhecida passa como veio."""
    name = (requested or "").lower()
    for family in ("haiku", "sonnet", "opus"):
        if family in name:
            return family
    return requested or "haiku"


def split_messages(messages):
    system = "\n\n".join(m["content"] for m in messages if m.get("role") == "system")
    rest = [m for m in messages if m.get("role") != "system"]
    if len(rest) == 1:
        return system, rest[0]["content"]
    prompt = "\n\n".join(f"[{m.get('role', 'user')}]\n{m['content']}" for m in rest)
    return system, prompt


def run_claude(model, system, prompt, schema=None):
    cmd = [
        CLAUDE, "-p", "--safe-mode", "--model", model, "--no-session-persistence", "--tools", "",
        "--strict-mcp-config", "--settings", '{"disableAllHooks":true}', "--output-format", "json",
    ]
    if system:
        cmd += ["--system-prompt", system]
    if schema is not None:
        # O claude recusa o metaschema 2020-12 que o ai-memory declara; sem a chave, valida igual.
        schema = {k: v for k, v in schema.items() if k != "$schema"}
        cmd += ["--json-schema", json.dumps(schema)]
    env = {k: v for k, v in os.environ.items() if not k.startswith(("CLAUDECODE", "CLAUDE_CODE_"))}
    WORKDIR.mkdir(parents=True, exist_ok=True)
    # Prompt pela stdin: a consolidação manda até ~100k tokens, acima do limite de um argumento.
    proc = subprocess.run(cmd, input=prompt, capture_output=True, text=True, timeout=TIMEOUT,
                          cwd=WORKDIR, env=env)
    try:
        out = json.loads(proc.stdout)
    except json.JSONDecodeError:
        raise RuntimeError(f"claude saiu {proc.returncode}: {(proc.stderr or proc.stdout)[-500:]}")
    if out.get("is_error"):
        raise RuntimeError(f"claude: {out.get('result') or out.get('subtype')}")
    return out


def completion(body):
    messages = body.get("messages") or []
    if not messages or not all(isinstance(m.get("content"), str) for m in messages):
        raise ValueError("messages precisa ter ao menos uma mensagem com content em texto")
    system, prompt = split_messages(messages)
    # O ai-memory manda o schema da resposta em response_format (json_schema) e recusa campo a mais;
    # sem repassar, o modelo inventa nomes (`score` no lugar de `relevance`) e o parse falha.
    rf = body.get("response_format") or {}
    schema = (rf.get("json_schema") or {}).get("schema") if rf.get("type") == "json_schema" else None
    with SLOTS:
        out = run_claude(cli_model(body.get("model")), system, prompt, schema)
    content = json.dumps(out["structured_output"]) if "structured_output" in out else out.get("result", "")
    u = out.get("usage") or {}
    prompt_tokens = sum(u.get(k, 0) for k in
                        ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
    return {
        "id": f"chatcmpl-{uuid.uuid4().hex}",
        "object": "chat.completion",
        "created": int(time.time()),
        "model": body.get("model") or "haiku",
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": content},
            "finish_reason": "length" if out.get("stop_reason") == "max_tokens" else "stop",
        }],
        "usage": {"prompt_tokens": prompt_tokens, "completion_tokens": u.get("output_tokens", 0),
                  "total_tokens": prompt_tokens + u.get("output_tokens", 0)},
    }


class Handler(BaseHTTPRequestHandler):
    token = b""

    def _send(self, status, payload):
        data = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def _error(self, status, message):
        self._send(status, {"error": {"message": message, "type": "claude_bridge_error"}})

    def _authorized(self):
        got = self.headers.get("Authorization", "").removeprefix("Bearer ").encode()
        return hmac.compare_digest(got, self.token)

    def do_GET(self):
        if not self._authorized():
            return self._error(401, "token inválido")
        if self.path.rstrip("/") == "/v1/models":
            return self._send(200, {"object": "list", "data": [
                {"id": m, "object": "model", "owned_by": "claude-bridge"} for m in ("haiku", "sonnet", "opus")]})
        self._error(404, "rota desconhecida")

    def do_POST(self):
        if not self._authorized():
            return self._error(401, "token inválido")
        if self.path.rstrip("/") != "/v1/chat/completions":
            return self._error(404, "rota desconhecida")
        length = int(self.headers.get("Content-Length") or 0)
        if length > MAX_BODY:
            return self._error(413, "corpo grande demais")
        try:
            body = json.loads(self.rfile.read(length))
            if body.get("stream"):
                return self._error(400, "stream não é suportado")
            started = time.monotonic()
            result = completion(body)
        except (ValueError, json.JSONDecodeError) as exc:
            return self._error(400, str(exc))
        except subprocess.TimeoutExpired:
            return self._error(504, f"claude passou de {TIMEOUT}s")
        except RuntimeError as exc:
            return self._error(502, str(exc))
        self.log_message("200 %s %.1fs in=%d out=%d", result["model"], time.monotonic() - started,
                         result["usage"]["prompt_tokens"], result["usage"]["completion_tokens"])
        self._send(200, result)

    def log_request(self, code="-", size="-"):
        pass  # só o log_message acima e os erros: nada do conteúdo vai para o journal


def main():
    token = TOKEN_FILE.read_text().strip().encode() if TOKEN_FILE.exists() else b""
    if len(token) < 16:
        sys.exit(f"claude-bridge: token ausente ou curto em {TOKEN_FILE} (gere com `claude-bridge token`)")
    Handler.token = token
    host, port = BIND.rsplit(":", 1)
    server = ThreadingHTTPServer((host, int(port)), Handler)
    print(f"claude-bridge ouvindo em http://{BIND}/v1", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
