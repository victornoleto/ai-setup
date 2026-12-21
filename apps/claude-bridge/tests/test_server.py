"""python3 -m unittest discover -s apps/claude-bridge/tests — usa um `claude` falso, não gasta cota."""

import json
import os
import stat
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from http.server import ThreadingHTTPServer
from pathlib import Path

FAKE = r"""#!/usr/bin/env python3
import json, sys
args = sys.argv[1:]
prompt = sys.stdin.read()
if "BOOM" in prompt:
    print(json.dumps({"is_error": True, "result": "limite atingido"})); sys.exit(1)
system = args[args.index("--system-prompt") + 1] if "--system-prompt" in args else ""
if "--json-schema" in args:  # como o claude real: texto livre em result, o objeto validado em structured_output
    schema = json.loads(args[args.index("--json-schema") + 1])
    if "$schema" in schema:  # como o claude real: não conhece o metaschema 2020-12
        print("Error: --json-schema is not a valid JSON Schema", file=sys.stderr); sys.exit(1)
    print(json.dumps({"is_error": False, "stop_reason": "tool_use", "result": "texto livre",
        "structured_output": {"title": schema["title"]}, "usage": {"output_tokens": 1}})); sys.exit(0)
print(json.dumps({"is_error": False, "stop_reason": "end_turn",
    "result": json.dumps({"args": args, "system": system, "prompt": prompt}),
    "usage": {"input_tokens": 3, "cache_creation_input_tokens": 10, "cache_read_input_tokens": 5, "output_tokens": 7}}))
"""


class BridgeTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = Path(tempfile.mkdtemp())
        fake = tmp / "claude"
        fake.write_text(FAKE)
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
        os.environ["CLAUDE_BRIDGE_CLAUDE"] = str(fake)
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
        import server
        cls.server = server
        server.Handler.token = b"t" * 32
        cls.httpd = ThreadingHTTPServer(("127.0.0.1", 0), server.Handler)
        threading.Thread(target=cls.httpd.serve_forever, daemon=True).start()
        cls.url = f"http://127.0.0.1:{cls.httpd.server_port}/v1/chat/completions"

    @classmethod
    def tearDownClass(cls):
        cls.httpd.shutdown()

    def post(self, body, token="t" * 32):
        req = urllib.request.Request(self.url, json.dumps(body).encode(),
                                     {"Authorization": f"Bearer {token}", "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req) as r:
                return r.status, json.load(r)
        except urllib.error.HTTPError as e:
            return e.code, json.load(e)

    def test_resposta_no_formato_openai(self):
        status, out = self.post({"model": "anthropic/claude-haiku-5.5", "messages": [
            {"role": "system", "content": "SYS"}, {"role": "user", "content": "oi"}]})
        self.assertEqual(status, 200)
        echo = json.loads(out["choices"][0]["message"]["content"])
        self.assertEqual((echo["system"], echo["prompt"]), ("SYS", "oi"))
        self.assertIn("--safe-mode", echo["args"])
        self.assertEqual(echo["args"][echo["args"].index("--model") + 1], "haiku")
        self.assertEqual(out["choices"][0]["finish_reason"], "stop")
        self.assertEqual(out["usage"], {"prompt_tokens": 18, "completion_tokens": 7, "total_tokens": 25})
        self.assertEqual(out["model"], "anthropic/claude-haiku-5.5")

    def test_token_errado_e_recusado(self):
        self.assertEqual(self.post({"messages": [{"role": "user", "content": "x"}]}, token="x")[0], 401)

    def test_erro_do_claude_vira_502(self):
        status, out = self.post({"messages": [{"role": "user", "content": "BOOM"}]})
        self.assertEqual(status, 502)
        self.assertIn("limite atingido", out["error"]["message"])

    def test_varias_mensagens_viram_transcricao(self):
        _, out = self.post({"messages": [{"role": "user", "content": "a"},
                                         {"role": "assistant", "content": "b"}, {"role": "user", "content": "c"}]})
        prompt = json.loads(out["choices"][0]["message"]["content"])["prompt"]
        self.assertEqual(prompt, "[user]\na\n\n[assistant]\nb\n\n[user]\nc")

    def test_response_format_vira_json_schema(self):
        _, out = self.post({"messages": [{"role": "user", "content": "x"}], "response_format": {
            "type": "json_schema", "json_schema": {"name": "Result", "schema": {
                "$schema": "https://json-schema.org/draft/2020-12/schema", "title": "Rerank"}}}})
        self.assertEqual(json.loads(out["choices"][0]["message"]["content"]), {"title": "Rerank"})
        self.assertEqual(out["choices"][0]["finish_reason"], "stop")

    def test_mensagem_invalida_vira_400(self):
        self.assertEqual(self.post({"messages": []})[0], 400)


if __name__ == "__main__":
    unittest.main()
