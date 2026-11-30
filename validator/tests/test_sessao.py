import json
import os
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import sessao
from sessao import ErroSessao, Respostas, caminho_evidencia, carregar, conferir

FIXTURE = Path(__file__).resolve().parent.parent / "fixtures" / "sessao-exemplo"


class Base(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.pasta = Path(self._tmp.name) / "s"
        shutil.copytree(FIXTURE, self.pasta)

    def tearDown(self):
        self._tmp.cleanup()

    def manifesto(self) -> dict:
        return json.loads((self.pasta / "validator.json").read_text())

    def salvar(self, m: dict) -> None:
        (self.pasta / "validator.json").write_text(json.dumps(m))

    def mutar(self, fn) -> list[str]:
        m = self.manifesto()
        fn(m)
        self.salvar(m)
        return conferir(self.pasta)


class TestConferir(Base):
    def test_fixture_validator(self):
        self.assertEqual(conferir(self.pasta), [])
        s = carregar(self.pasta)
        self.assertEqual(len(s["grupos"]), 3)
        self.assertEqual(len(s["itens"]), 9)

    def test_versao(self):
        self.assertIn("versao: precisa ser 1", self.mutar(lambda m: m.update(versao=2)))

    def test_titulo_longo(self):
        self.assertIn("titulo: no máximo 120 caracteres", self.mutar(lambda m: m.update(titulo="x" * 121)))

    def test_grupo_inexistente(self):
        def f(m):
            m["itens"][0]["grupo"] = "X"
        self.assertIn("itens[0].grupo: grupo 'X' não existe", self.mutar(f))

    def test_id_repetido(self):
        def f(m):
            m["itens"][4]["id"] = "b110-01"
        self.assertIn("itens[4].id: repetido ('b110-01')", self.mutar(f))

    def test_id_invalido(self):
        def f(m):
            m["itens"][0]["id"] = "Com Espaço"
        self.assertIn("itens[0].id: use [a-z0-9._-], até 64 caracteres", self.mutar(f))

    def test_contexto_longo(self):
        def f(m):
            m["itens"][0]["contexto"] = "x" * 601
        self.assertIn("itens[0].contexto: no máximo 600 caracteres", self.mutar(f))

    def test_link_javascript(self):
        def f(m):
            m["itens"][0]["link"] = "javascript:alert(1)"
        self.assertIn("itens[0].link: só http:// ou https://", self.mutar(f))

    def test_decidir_opcoes_fora_da_faixa(self):
        def uma(m):
            m["itens"][7]["opcoes"] = m["itens"][7]["opcoes"][:1]
        def dez(m):
            m["itens"][7]["opcoes"] = [{"id": f"o{i}", "rotulo": str(i)} for i in range(10)]
        self.assertIn("itens[7].opcoes: de 2 a 9 opções", self.mutar(uma))
        self.assertIn("itens[7].opcoes: de 2 a 9 opções", self.mutar(dez))

    def test_duas_recomendadas(self):
        def f(m):
            m["itens"][7]["opcoes"][1]["recomendada"] = True
        self.assertIn("itens[7].opcoes: no máximo uma recomendada", self.mutar(f))

    def test_evidencia_tipo_desconhecido(self):
        def f(m):
            m["itens"][0]["evidencias"][0]["tipo"] = "pdf"
        self.assertIn("itens[0].evidencias[0].tipo: use imagem, antes_depois, log, diff ou video", self.mutar(f))

    def test_log_com_arquivo_e_texto(self):
        def f(m):
            m["itens"][2]["evidencias"][0]["texto"] = "x"
        self.assertIn("itens[2].evidencias[0]: use arquivo ou texto, não os dois", self.mutar(f))

    def test_extensao_de_imagem(self):
        (self.pasta / "evidencias" / "x.bmp").write_bytes(b"BM")
        def f(m):
            m["itens"][0]["evidencias"][0]["arquivo"] = "evidencias/x.bmp"
        self.assertIn("itens[0].evidencias[0].arquivo: extensão não aceita para imagem", self.mutar(f))

    def test_arquivo_inexistente(self):
        def f(m):
            m["itens"][0]["evidencias"][0]["arquivo"] = "evidencias/nada.png"
        self.assertIn("itens[0].evidencias[0].arquivo: não existe", self.mutar(f))

    def test_campo_obrigatorio(self):
        def f(m):
            del m["itens"][1]["titulo"]
        self.assertIn("itens[1].titulo: obrigatório", self.mutar(f))

    def test_tipo_de_item(self):
        def f(m):
            m["itens"][1]["tipo"] = "olhar"
        self.assertIn("itens[1].tipo: use validar ou decidir", self.mutar(f))

    def test_json_malformado_vira_erro_legivel(self):
        (self.pasta / "validator.json").write_text("{")
        self.assertEqual(conferir(self.pasta), ["validator.json: JSON inválido (linha 1, coluna 2)"])

    def test_sem_manifesto(self):
        (self.pasta / "validator.json").unlink()
        self.assertEqual(conferir(self.pasta), ["validator.json: não existe"])

    def test_traversal(self):
        for alvo in ("evidencias/../validator.json", "/etc/passwd"):
            def f(m, alvo=alvo):
                m["itens"][0]["evidencias"][0]["arquivo"] = alvo
            self.assertIn("itens[0].evidencias[0].arquivo: fora de evidencias/", self.mutar(f), alvo)
        os.symlink("/etc/hosts", self.pasta / "evidencias" / "fora.svg")
        def g(m):
            m["itens"][0]["evidencias"][0]["arquivo"] = "evidencias/fora.svg"
        self.assertIn("itens[0].evidencias[0].arquivo: fora de evidencias/", self.mutar(g))
        self.assertIsNone(caminho_evidencia(self.pasta, "../validator.json"))
        self.assertIsNone(caminho_evidencia(self.pasta, "fora.svg"))
        self.assertIsNotNone(caminho_evidencia(self.pasta, "antes.svg"))

    def test_carregar_levanta(self):
        self.mutar(lambda m: m.update(versao=3))
        with self.assertRaises(ErroSessao) as c:
            carregar(self.pasta)
        self.assertIn("versao: precisa ser 1", c.exception.erros)

    def test_recomendada_vem_primeiro(self):
        item = carregar(self.pasta)["itens"][8]
        self.assertEqual([o["id"] for o in item["opcoes"]], ["sim", "nao"])


class TestRespostas(Base):
    def abrir(self) -> Respostas:
        r = Respostas(self.pasta, carregar(self.pasta))
        r.abrir()
        return r

    def disco(self) -> dict:
        return json.loads((self.pasta / "respostas.json").read_text())

    def test_gravar_aprovado(self):
        r = self.abrir()
        em = r.gravar("b110-01", {"estado": "aprovado"})
        self.assertRegex(em, r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$")
        self.assertEqual(self.disco()["respostas"]["b110-01"]["estado"], "aprovado")

    def test_mudanca_exige_texto(self):
        with self.assertRaisesRegex(ValueError, "^texto: obrigatório em mudanca$"):
            self.abrir().gravar("b110-01", {"estado": "mudanca", "texto": "  "})

    def test_aprovado_em_decidir_400(self):
        with self.assertRaisesRegex(ValueError, "^estado: 'aprovado' não vale para decidir$"):
            self.abrir().gravar("d009", {"estado": "aprovado"})

    def test_decidido_em_validar(self):
        with self.assertRaisesRegex(ValueError, "^estado: 'decidido' não vale para validar$"):
            self.abrir().gravar("b110-01", {"estado": "decidido", "opcao": "a"})

    def test_decidido_exige_opcao_ou_texto(self):
        r = self.abrir()
        with self.assertRaisesRegex(ValueError, "^opcao: escolha uma opção ou escreva um texto$"):
            r.gravar("d009", {"estado": "decidido"})
        r.gravar("d009", {"estado": "decidido", "texto": "Outro nome: Quantbox"})
        self.assertEqual(self.disco()["respostas"]["d009"]["texto"], "Outro nome: Quantbox")

    def test_opcao_inexistente(self):
        with self.assertRaisesRegex(ValueError, "^opcao: 'z' não existe$"):
            self.abrir().gravar("d009", {"estado": "decidido", "opcao": "z"})

    def test_estado_invalido(self):
        with self.assertRaisesRegex(ValueError, "^estado: use aprovado, mudanca, pulado ou decidido$"):
            self.abrir().gravar("b110-01", {"estado": "ok"})

    def test_texto_longo(self):
        with self.assertRaisesRegex(ValueError, "^texto: no máximo 20000 caracteres$"):
            self.abrir().gravar("b110-01", {"estado": "mudanca", "texto": "x" * 20001})

    def test_item_inexistente(self):
        with self.assertRaises(KeyError):
            self.abrir().gravar("nada", {"estado": "aprovado"})

    def test_apagar(self):
        r = self.abrir()
        r.gravar("b110-01", {"estado": "aprovado"})
        r.apagar("b110-01")
        self.assertNotIn("b110-01", self.disco()["respostas"])

    def test_escrita_atomica(self):
        r = self.abrir()
        r.gravar("b110-01", {"estado": "aprovado"})
        antes = (self.pasta / "respostas.json").read_text()
        with patch.object(sessao.os, "replace", side_effect=OSError("disco cheio")):
            with self.assertRaises(OSError):
                r.gravar("b110-02", {"estado": "pulado"})
        self.assertEqual((self.pasta / "respostas.json").read_text(), antes)
        self.assertEqual([p.name for p in self.pasta.glob("respostas*.tmp")], [])

    def test_reabrir_mantem_respostas_e_soma_rodada(self):
        r = self.abrir()
        r.gravar("b110-01", {"estado": "aprovado"})
        r.gravar("b110-02", {"estado": "pulado"})
        r.enviar()
        doc = self.abrir().documento()
        self.assertEqual(doc["rodada"], 2)
        self.assertIsNone(doc["enviado_em"])
        self.assertEqual(set(doc["respostas"]), {"b110-01", "b110-02"})
        self.assertEqual(doc["respostas"]["b110-02"]["rodada"], 1)

    def test_ids_sumidos_sao_mantidos(self):
        r = self.abrir()
        r.gravar("b107-02", {"estado": "aprovado"})
        m = self.manifesto()
        m["itens"] = [i for i in m["itens"] if i["id"] != "b107-02"]
        self.salvar(m)
        r2 = self.abrir()
        r2.gravar("b110-01", {"estado": "aprovado"})
        self.assertIn("b107-02", self.disco()["respostas"])

    def test_enviar_grava_enviado_em(self):
        r = self.abrir()
        doc = r.enviar()
        self.assertIsNotNone(doc["enviado_em"])
        self.assertEqual(self.disco()["enviado_em"], doc["enviado_em"])

    def test_primeira_abertura(self):
        doc = self.abrir().documento()
        self.assertEqual(doc, {"versao": 1, "rodada": 1, "enviado_em": None, "respostas": {}})


if __name__ == "__main__":
    unittest.main()
