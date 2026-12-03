import http.client
import json
import re
import shutil
import tempfile
import threading
import unittest
from pathlib import Path
from urllib.parse import quote

import server

FIXTURE = Path(__file__).resolve().parent.parent / "fixtures" / "sessao-exemplo"
CSP = ("default-src 'self'; img-src 'self' data:; media-src 'self'; style-src 'self' 'unsafe-inline'; "
       "connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
S1 = "a1b2c3d-cabecalho-da-tabela-de-estatisticas"
S2 = "d4e5f6a-calculadora-de-letf-guarda-o-estado-na-url"
D1 = "nome-do-produto"
TEXTO = {"tipo": "comentario", "secao": S1, "bloco": 0, "trecho": "Vol", "ancora": {"de": 15, "ate": 18},
         "texto": "Por quê?"}


class TestServer(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.pasta = Path(self._tmp.name) / "s"
        shutil.copytree(FIXTURE, self.pasta)
        self.srv = None
        self.subir()

    def tearDown(self):
        self.parar()
        self._tmp.cleanup()

    def subir(self):
        self.srv = server.criar_servidor(self.pasta, 0)
        self.port = self.srv.server_port
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def parar(self):
        self.srv.shutdown()
        self.srv.server_close()

    def req(self, metodo, caminho, corpo=None, headers=None, token=True, origin=True, host=None):
        c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        h = {"Host": host or f"127.0.0.1:{self.port}"}
        if metodo != "GET":
            if origin:
                h["Origin"] = f"http://127.0.0.1:{self.port}"
            if token:
                h["X-Review-Token"] = self.srv.token
            h["Content-Type"] = "application/json"
        h.update(headers or {})
        dados = corpo if isinstance(corpo, (bytes, type(None))) else json.dumps(corpo).encode()
        c.request(metodo, caminho, body=dados, headers=h)
        r = c.getresponse()
        body = r.read()
        c.close()
        return r, body

    def json(self, metodo, caminho, corpo=None, **kw):
        r, body = self.req(metodo, caminho, corpo, **kw)
        return r.status, json.loads(body)

    def sessao(self) -> dict:
        return self.json("GET", "/api/sessao")[1]

    def disco(self) -> dict:
        return json.loads((self.pasta / "respostas.json").read_text(encoding="utf-8"))

    # --- leitura --------------------------------------------------------------------------------------------
    def test_index_injeta_token(self):
        r, body = self.req("GET", "/")
        self.assertEqual(r.status, 200)
        m = re.search(rb'<meta name="review-token" content="([^"]+)">', body)
        self.assertIsNotNone(m)
        self.assertEqual(m.group(1).decode(), self.srv.token)

    def test_sessao_devolve_secoes_e_blocos(self):
        status, d = self.json("GET", "/api/sessao")
        self.assertEqual(status, 200)
        self.assertEqual(set(d), {"titulo", "pasta", "cabecalho", "abertura", "secoes", "arquivos", "anotacoes",
                                  "decisoes", "comentario_geral", "rodada"})  # o patch não vai: o modal pede por arquivo
        self.assertEqual(d["titulo"], "Tabela de estatísticas legível e calculadora de LETF com estado na URL")
        self.assertEqual((d["pasta"], d["rodada"], d["anotacoes"], d["decisoes"], d["comentario_geral"]),
                         (str(self.pasta), 1, [], {}, ""))
        self.assertEqual(d["cabecalho"]["alvo"], "develop..feat/b110-estatisticas")
        self.assertEqual([b["tipo"] for b in d["abertura"]], ["md"])
        self.assertEqual([s["id"] for s in d["secoes"]], ["resumo", S1, S2, "decisoes"])
        self.assertEqual(set(d["secoes"][1]), {"id", "titulo", "hash", "estado", "mudou", "nova", "subtitulos", "blocos"})
        self.assertEqual((d["secoes"][1]["estado"], d["secoes"][1]["mudou"], d["secoes"][1]["nova"]),
                         ("pendente", False, False))
        self.assertEqual([b["tipo"] for b in d["secoes"][1]["blocos"]],
                         ["md", "imagem", "imagem", "antes_depois", "diff", "md"])
        self.assertEqual(len(d["secoes"][1]["blocos"][4]["arquivos_diff"][0]["hunks"]), 1)
        self.assertEqual([a["caminho"] for a in d["arquivos"]], [
            "web/src/app/backtest/results/stats-table.html", "web/src/app/calc/letf-url.ts", "docs/calculadoras.md"])

    def test_arquivo_do_patch(self):
        status, d = self.json("GET", "/api/arquivo?caminho=" + quote("web/src/app/calc/letf-url.ts", safe=""))
        self.assertEqual((status, d["caminho"], len(d["hunks"])), (200, "web/src/app/calc/letf-url.ts", 1))
        self.assertEqual(d["hunks"][0]["linhas"][0], {"tipo": "+", "antigo": None, "novo": 1,
                                                     "texto": "export interface Estado { L: number }"})

    def test_arquivo_fora_do_patch_404(self):
        for caminho in ("/api/arquivo?caminho=web/src/app/calc/calc.component.ts", "/api/arquivo",
                        "/api/arquivo?caminho=../review.md"):
            status, d = self.json("GET", caminho)
            self.assertEqual((status, list(d)), (404, ["erro"]), caminho)

    def test_arquivo_com_espaco_e_binario(self):
        self.parar()
        (self.pasta / "evidencias" / "alvo.diff").write_text(
            "diff --git a/img/logo.png b/img/logo.png\nindex 1234567..89abcde 100644\n"
            "Binary files a/img/logo.png and b/img/logo.png differ\n"
            "diff --git a/docs/guia rapido.md b/docs/guia rapido.md\nindex 1111111..2222222 100644\n"
            "--- a/docs/guia rapido.md\t\n+++ b/docs/guia rapido.md\t\n@@ -1,2 +1,2 @@\n # Guia\n-velho\n+novo\n",
            encoding="utf-8")
        self.subir()
        self.assertEqual(self.sessao()["arquivos"], [{"caminho": "img/logo.png", "adicoes": 0, "remocoes": 0},
                                                     {"caminho": "docs/guia rapido.md", "adicoes": 1, "remocoes": 1}])
        self.assertEqual(self.json("GET", "/api/arquivo?caminho=img/logo.png"),
                         (200, {"caminho": "img/logo.png", "hunks": []}))
        status, d = self.json("GET", "/api/arquivo?caminho=docs/guia%20rapido.md")
        self.assertEqual((status, len(d["hunks"])), (200, 1))

    def test_pulso(self):
        self.assertEqual(self.json("GET", "/api/pulso"), (200, {"rodada": 1, "pasta": str(self.pasta)}))
        self.json("GET", "/api/pulso?pasta=" + quote("/outra/pasta", safe=""))
        self.assertFalse(self.srv.pulso.is_set())  # só a página desta pasta conta como página esperando
        self.json("GET", "/api/pulso?pasta=" + quote(str(self.pasta), safe=""))
        self.assertTrue(self.srv.pulso.is_set())

    def test_evidencia_servida_com_mime(self):
        r, body = self.req("GET", "/evidencias/antes.svg")
        self.assertEqual(r.status, 200)
        self.assertEqual(r.getheader("Content-Type"), "image/svg+xml")
        self.assertTrue(body.startswith(b"<svg"))

    def test_evidencia_fora_404(self):
        for p in ("/evidencias/../review.md", "/evidencias/%2e%2e/review.md", "/evidencias/nada.png", "/review.md",
                  "/respostas.json", "/rodada-2/review.md"):
            r, _ = self.req("GET", p)
            self.assertEqual(r.status, 404, p)

    # --- defesas --------------------------------------------------------------------------------------------
    def test_host_errado_403(self):
        for caminho in ("/api/sessao", "/api/pulso", "/api/arquivo?caminho=docs/calculadoras.md"):
            r, _ = self.req("GET", caminho, host=f"evil.test:{self.port}")
            self.assertEqual(r.status, 403, caminho)
        r, _ = self.req("PUT", "/api/secoes/resumo", {}, host=f"evil.test:{self.port}")
        self.assertEqual(r.status, 403)

    def test_escrita_sem_token_ou_origem_403(self):
        rotas = (("PUT", "/api/secoes/resumo"), ("DELETE", "/api/secoes/resumo"), ("PUT", "/api/anotacoes/a1"),
                 ("DELETE", "/api/anotacoes/a1"), ("PUT", f"/api/decisoes/{D1}"), ("DELETE", f"/api/decisoes/{D1}"),
                 ("PUT", "/api/geral"), ("POST", "/api/enviar"))
        for metodo, caminho in rotas:
            for nome, kw in (("sem token", {"token": False}), ("token errado", {"headers": {"X-Review-Token": "x"}}),
                             ("sem origem", {"origin": False}), ("origem errada", {"headers": {"Origin": "http://evil.test"}})):
                r, _ = self.req(metodo, caminho, {}, **kw)
                self.assertEqual(r.status, 403, f"{metodo} {caminho} {nome}")
        self.assertEqual(self.disco()["secoes"], {})
        self.assertFalse(self.srv.enviado.is_set())

    def test_token_de_outra_rodada_403(self):
        velho = self.srv.token
        self.parar()
        self.subir()
        r, _ = self.req("PUT", "/api/secoes/resumo", {}, headers={"X-Review-Token": velho})
        self.assertEqual(r.status, 403)

    def test_corpo_grande_413(self):
        r, _ = self.req("PUT", "/api/anotacoes/a1", b"x" * 520_000)
        self.assertEqual(r.status, 413)

    def test_corpo_que_nao_e_json_400(self):
        for corpo in (b"{nao json", b"[1]"):
            r, _ = self.req("PUT", "/api/anotacoes/a1", corpo)
            self.assertEqual(r.status, 400)

    def test_metodo_nao_permitido_405(self):
        for metodo, caminho in (("PATCH", "/api/sessao"), ("POST", "/api/secoes/resumo"), ("DELETE", "/api/geral"),
                                ("PUT", "/api/enviar"), ("PUT", "/api/secoes/a/b"), ("PUT", "/api/outra/x")):
            r, _ = self.req(metodo, caminho, {})
            self.assertEqual(r.status, 405, f"{metodo} {caminho}")

    def test_headers_seguranca(self):
        for p in ("/", "/api/sessao", "/api/pulso", "/evidencias/antes.svg"):
            r, _ = self.req("GET", p)
            self.assertEqual(r.getheader("Content-Security-Policy"), CSP, p)
            self.assertEqual(r.getheader("X-Content-Type-Options"), "nosniff")
            self.assertEqual(r.getheader("Cache-Control"), "no-store")

    # --- escrita --------------------------------------------------------------------------------------------
    def test_aprovar_secao(self):
        status, d = self.json("PUT", "/api/secoes/resumo", {})
        self.assertEqual((status, list(d)), (200, ["em"]))
        self.assertEqual(self.disco()["secoes"]["resumo"]["em"], d["em"])
        self.assertEqual(self.sessao()["secoes"][0]["estado"], "aprovada")
        self.assertEqual(self.json("DELETE", "/api/secoes/resumo"), (200, {"ok": True}))
        self.assertEqual(self.sessao()["secoes"][0]["estado"], "pendente")
        for metodo in ("PUT", "DELETE"):
            for sid in ("nao-existe", "inicio"):
                status, d = self.json(metodo, f"/api/secoes/{sid}", {})
                self.assertEqual((status, d), (404, {"erro": f"seção '{sid}' não existe"}))

    def test_anotacao_criar_atualizar_remover(self):
        status, an = self.json("PUT", "/api/anotacoes/a1", TEXTO)
        self.assertEqual((status, an["id"], an["trecho"], [m["texto"] for m in an["conversa"]]),
                         (200, "a1", "Vol", ["Por quê?"]))
        status, an = self.json("PUT", "/api/anotacoes/a1", {"tipo": "pergunta", "texto": "Por que não por extenso?"})
        self.assertEqual((status, an["tipo"], [m["texto"] for m in an["conversa"]]),
                         (200, "pergunta", ["Por que não por extenso?"]))
        self.assertEqual(self.sessao()["anotacoes"], [an])
        self.assertEqual(self.disco()["anotacoes"], [an])
        self.assertEqual(self.json("DELETE", "/api/anotacoes/a1"), (200, {"ok": True}))
        self.assertEqual(self.json("DELETE", "/api/anotacoes/a1"), (404, {"erro": "anotação 'a1' não existe"}))
        self.assertEqual(self.sessao()["anotacoes"], [])

    def test_anotacao_invalida_400_com_campo(self):
        casos = (({**TEXTO, "tipo": "elogio"}, "tipo"), ({**TEXTO, "texto": ""}, "texto"),
                 ({**TEXTO, "texto": "x" * 20_001}, "texto"), ({**TEXTO, "secao": "nao-existe"}, "secao"),
                 ({**TEXTO, "bloco": 99}, "bloco"))
        for corpo, campo in casos:
            status, d = self.json("PUT", "/api/anotacoes/a1", corpo)
            self.assertEqual((status, d["campo"]), (400, campo), d)
            self.assertTrue(d["erro"].startswith(f"{campo}: "))
        status, d = self.json("PUT", "/api/anotacoes/Id%20Ruim", TEXTO)
        self.assertEqual((status, d["campo"]), (400, "id"))
        self.assertEqual(self.disco()["anotacoes"], [])

    def test_decisao(self):
        status, d = self.json("PUT", f"/api/decisoes/{D1}", {"opcao": "quantfolio"})
        self.assertEqual((status, list(d)), (200, ["em"]))
        self.assertEqual(self.sessao()["decisoes"][D1]["opcao"], "quantfolio")
        status, d = self.json("PUT", f"/api/decisoes/{D1}", {"opcao": "nao-existe"})
        self.assertEqual((status, d["campo"]), (400, "opcao"))
        self.assertEqual(self.json("PUT", "/api/decisoes/nada", {"opcao": "a"}),
                         (404, {"erro": "decisão 'nada' não existe"}))
        self.assertEqual(self.json("DELETE", f"/api/decisoes/{D1}"), (200, {"ok": True}))
        self.assertEqual(self.sessao()["decisoes"], {})
        self.assertEqual(self.json("DELETE", "/api/decisoes/nada")[0], 404)

    def test_geral(self):
        self.assertEqual(self.json("PUT", "/api/geral", {"texto": "geral"}), (200, {"ok": True}))
        self.assertEqual(self.sessao()["comentario_geral"], "geral")
        status, d = self.json("PUT", "/api/geral", {"texto": "x" * 20_001})
        self.assertEqual((status, d["campo"]), (400, "texto"))

    def test_enviar_devolve_veredito_e_encerra(self):
        self.json("PUT", "/api/anotacoes/a1", TEXTO)
        self.assertFalse(self.srv.enviado.is_set())
        self.assertEqual(self.json("POST", "/api/enviar", {}), (200, {"ok": True, "veredito": "mudancas"}))
        self.assertTrue(self.srv.enviado.is_set())
        disco = self.disco()
        self.assertTrue(disco["enviado_em"])
        self.assertEqual((disco["veredito"], len(disco["lido"])), ("mudancas", 4))

    def test_segunda_rodada_traz_replica_e_o_que_mudou(self):
        self.json("PUT", "/api/anotacoes/a1", TEXTO)
        for sid in ("resumo", S1, S2):
            self.json("PUT", f"/api/secoes/{sid}", {})
        self.json("POST", "/api/enviar", {})
        self.parar()
        shutil.copy(self.pasta / "rodada-2" / "review.md", self.pasta / "review.md")
        (self.pasta / "replicas.json").write_text(json.dumps(
            {"rodada": 1, "replicas": {"a1": {"estado": "feito", "texto": "Troquei.", "commit": "9f8e7d6"}}}))
        self.subir()
        d = self.sessao()
        self.assertEqual(d["rodada"], 2)
        self.assertEqual([(m["de"], m["texto"]) for m in d["anotacoes"][0]["conversa"]],
                         [("dono", "Por quê?"), ("agente", "Troquei.")])
        estados = {s["id"]: (s["estado"], s["mudou"], s["nova"]) for s in d["secoes"]}
        self.assertEqual(estados["resumo"], ("aprovada", False, False))
        self.assertEqual(estados[S1], ("pendente", True, False))
        self.assertEqual(estados["9f8e7d6-rotulo-do-botao-de-informacao-em-portugues"], ("pendente", False, True))
        self.assertEqual(estados["decisoes"], ("pendente", False, False))


if __name__ == "__main__":
    unittest.main()
