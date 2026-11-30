import http.client
import json
import re
import shutil
import tempfile
import threading
import unittest
from pathlib import Path

import server

FIXTURE = Path(__file__).resolve().parent.parent / "fixtures" / "sessao-exemplo"
CSP = ("default-src 'self'; img-src 'self' data:; media-src 'self'; style-src 'self' 'unsafe-inline'; "
       "connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")


class TestServer(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.pasta = Path(self._tmp.name) / "s"
        shutil.copytree(FIXTURE, self.pasta)
        self.srv = server.criar_servidor(self.pasta, 0)
        self.port = self.srv.server_port
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def tearDown(self):
        self.srv.shutdown()
        self.srv.server_close()
        self._tmp.cleanup()

    def req(self, metodo, caminho, corpo=None, headers=None, token=True, origin=True, host=None):
        c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        h = {"Host": host or f"127.0.0.1:{self.port}"}
        if metodo != "GET":
            if origin:
                h["Origin"] = f"http://127.0.0.1:{self.port}"
            if token:
                h["X-Validator-Token"] = self.srv.token
            h["Content-Type"] = "application/json"
        h.update(headers or {})
        dados = corpo if isinstance(corpo, (bytes, type(None))) else json.dumps(corpo).encode()
        c.request(metodo, caminho, body=dados, headers=h)
        r = c.getresponse()
        body = r.read()
        c.close()
        return r, body

    def test_index_injeta_token(self):
        r, body = self.req("GET", "/")
        self.assertEqual(r.status, 200)
        m = re.search(rb'<meta name="validator-token" content="([^"]+)">', body)
        self.assertIsNotNone(m)
        self.assertEqual(m.group(1).decode(), self.srv.token)

    def test_api_sessao(self):
        r, body = self.req("GET", "/api/sessao")
        d = json.loads(body)
        self.assertEqual(r.status, 200)
        self.assertEqual(d["titulo"], "Portfolio — validações pós-run 2026-11-23")
        self.assertEqual(len(d["itens"]), 9)
        self.assertEqual(d["rodada"], 1)
        self.assertEqual(d["respostas"], {})
        self.assertEqual(d["pasta"], str(self.pasta))

    def test_evidencia_servida_com_mime(self):
        r, body = self.req("GET", "/evidencias/antes.svg")
        self.assertEqual(r.status, 200)
        self.assertEqual(r.getheader("Content-Type"), "image/svg+xml")
        self.assertTrue(body.startswith(b"<svg"))

    def test_evidencia_fora_404(self):
        for p in ("/evidencias/../validator.json", "/evidencias/%2e%2e/validator.json", "/evidencias/nada.png",
                  "/validator.json"):
            r, _ = self.req("GET", p)
            self.assertEqual(r.status, 404, p)

    def test_host_errado_403(self):
        r, _ = self.req("GET", "/api/sessao", host=f"evil.test:{self.port}")
        self.assertEqual(r.status, 403)

    def test_put_sem_token_403(self):
        r, _ = self.req("PUT", "/api/respostas/b110-01", {"estado": "aprovado"}, token=False)
        self.assertEqual(r.status, 403)

    def test_put_token_errado_403(self):
        r, _ = self.req("PUT", "/api/respostas/b110-01", {"estado": "aprovado"},
                        headers={"X-Validator-Token": "x"})
        self.assertEqual(r.status, 403)

    def test_put_origin_errado_403(self):
        r, _ = self.req("PUT", "/api/respostas/b110-01", {"estado": "aprovado"},
                        headers={"Origin": "http://evil.test"})
        self.assertEqual(r.status, 403)

    def test_put_grava(self):
        r, body = self.req("PUT", "/api/respostas/b110-01", {"estado": "aprovado"})
        self.assertEqual(r.status, 200)
        self.assertIn("em", json.loads(body))
        disco = json.loads((self.pasta / "respostas.json").read_text())
        self.assertEqual(disco["respostas"]["b110-01"]["estado"], "aprovado")

    def test_put_corpo_invalido_400(self):
        r, body = self.req("PUT", "/api/respostas/b110-01", {"estado": "mudanca"})
        self.assertEqual(r.status, 400)
        self.assertEqual(json.loads(body), {"erro": "texto: obrigatório em mudanca (ou ao menos uma anotação)", "campo": "texto"})
        r, body = self.req("PUT", "/api/respostas/b110-01", b"{nao json")
        self.assertEqual(r.status, 400)

    def test_put_item_inexistente_404(self):
        r, _ = self.req("PUT", "/api/respostas/nada", {"estado": "aprovado"})
        self.assertEqual(r.status, 404)

    def test_corpo_grande_413(self):
        r, _ = self.req("PUT", "/api/respostas/b110-01", b"x" * 520_000)
        self.assertEqual(r.status, 413)

    def test_put_com_anotacoes_e_sessao_traz_diff(self):
        an = {"id": "a1", "alvo": "evidencia:0", "tipo": "comentario", "texto": "aqui",
              "linhas": {"arquivo": "x.html", "lado": "novo", "de": 13, "ate": 13}}
        r, _ = self.req("PUT", "/api/respostas/b107-01", {"estado": "mudanca", "anotacoes": [an]})
        self.assertEqual(r.status, 200)
        _, body = self.req("GET", "/api/sessao")
        d = json.loads(body)
        self.assertEqual(d["respostas"]["b107-01"]["anotacoes"], [an])
        ev = next(i for i in d["itens"] if i["id"] == "b107-01")["evidencias"][0]
        self.assertEqual(len(ev["arquivos_diff"][0]["hunks"]), 1)

    def test_comentario_geral(self):
        r, _ = self.req("PUT", "/api/geral", {"texto": "geral"})
        self.assertEqual(r.status, 200)
        _, body = self.req("GET", "/api/sessao")
        self.assertEqual(json.loads(body)["comentario_geral"], "geral")
        r, _ = self.req("PUT", "/api/geral", {"texto": "x"}, token=False)
        self.assertEqual(r.status, 403)

    def test_texto_acima_do_limite_400(self):
        r, body = self.req("PUT", "/api/respostas/b110-01", {"estado": "mudanca", "texto": "x" * 20_001})
        self.assertEqual(r.status, 400)
        self.assertEqual(json.loads(body)["campo"], "texto")

    def test_delete_desfaz(self):
        self.req("PUT", "/api/respostas/b110-01", {"estado": "aprovado"})
        r, _ = self.req("DELETE", "/api/respostas/b110-01")
        self.assertEqual(r.status, 200)
        _, body = self.req("GET", "/api/sessao")
        self.assertEqual(json.loads(body)["respostas"], {})

    def test_metodo_nao_permitido_405(self):
        r, _ = self.req("PATCH", "/api/sessao", {})
        self.assertEqual(r.status, 405)

    def test_headers_seguranca(self):
        for p in ("/", "/api/sessao", "/evidencias/antes.svg"):
            r, _ = self.req("GET", p)
            self.assertEqual(r.getheader("Content-Security-Policy"), CSP, p)
            self.assertEqual(r.getheader("X-Content-Type-Options"), "nosniff")
            self.assertEqual(r.getheader("Cache-Control"), "no-store")

    def test_enviar_seta_evento(self):
        self.assertFalse(self.srv.enviado.is_set())
        r, body = self.req("POST", "/api/enviar", {})
        self.assertEqual(r.status, 200)
        self.assertEqual(json.loads(body), {"ok": True})
        self.assertTrue(self.srv.enviado.is_set())
        self.assertIsNotNone(json.loads((self.pasta / "respostas.json").read_text())["enviado_em"])


if __name__ == "__main__":
    unittest.main()
