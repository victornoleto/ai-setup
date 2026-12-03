import json
import os
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import sessao
from documento import carregar
from sessao import ErroSessao, Respostas, caminho_evidencia, conferir_replicas

FIXTURE = Path(__file__).resolve().parent.parent / "fixtures" / "sessao-exemplo"
S1 = "a1b2c3d-cabecalho-da-tabela-de-estatisticas"   # blocos: md, imagem, imagem, antes_depois, diff, md
S2 = "d4e5f6a-calculadora-de-letf-guarda-o-estado-na-url"  # blocos: md, diff, log, imagem, md
NOVA = "9f8e7d6-rotulo-do-botao-de-informacao-em-portugues"
SECOES = ["resumo", S1, S2, "decisoes"]
D1 = "nome-do-produto"
D2 = "subir-o-limite-de-portfolios-por-backtest-de-5-para-10"
ARQ = "web/src/app/backtest/results/stats-table.html"
TEXTO = {"tipo": "comentario", "secao": S1, "bloco": 0, "trecho": "Vol", "ancora": {"de": 15, "ate": 18},
         "texto": "Por quê?"}
LINHAS = {"arquivo": ARQ, "lado": "novo", "de": 13, "ate": 14}
REGIAO = {"x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4}


class Base(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.pasta = Path(self._tmp.name) / "s"
        shutil.copytree(FIXTURE, self.pasta)

    def tearDown(self):
        self._tmp.cleanup()

    def abrir(self) -> Respostas:
        r = Respostas(self.pasta, carregar(self.pasta))
        r.abrir()
        return r

    def disco(self) -> dict:
        return json.loads((self.pasta / "respostas.json").read_text(encoding="utf-8"))

    def rodada_2(self) -> None:
        shutil.copy(self.pasta / "rodada-2" / "review.md", self.pasta / "review.md")

    def replicas(self, conteudo: object) -> None:
        texto = conteudo if isinstance(conteudo, str) else json.dumps(conteudo)
        (self.pasta / "replicas.json").write_text(texto, encoding="utf-8")

    def tudo_aprovado(self, r: Respostas) -> None:
        for s in SECOES:
            r.aprovar(s)
        r.decidir(D1, {"opcao": "quantfolio"})
        r.decidir(D2, {"texto": "Depois do lançamento."})


class TestCaminho(Base):
    def test_traversal(self):
        os.symlink("/etc/hosts", self.pasta / "evidencias" / "fora.svg")
        self.assertIsNone(caminho_evidencia(self.pasta, "../review.md"))
        self.assertIsNone(caminho_evidencia(self.pasta, "fora.svg"))
        self.assertIsNone(caminho_evidencia(self.pasta, "/etc/passwd"))
        self.assertIsNotNone(caminho_evidencia(self.pasta, "antes.svg"))


class TestParseDiff(unittest.TestCase):
    def test_varios_arquivos_e_hunks(self):
        txt = ("diff --git a/x.py b/x.py\nindex 1..2 100644\n--- a/x.py\n+++ b/x.py\n@@ -1,2 +1,2 @@ def f():\n-a\n+b\n c\n"
               "@@ -10 +10,2 @@\n z\n+w\n\\ No newline at end of file\n"
               "diff --git a/novo.txt b/novo.txt\nnew file mode 100644\n--- /dev/null\n+++ b/novo.txt\n@@ -0,0 +1 @@\n+oi\n")
        arqs = sessao.parse_diff(txt)
        self.assertEqual([a["arquivo"] for a in arqs], ["x.py", "novo.txt"])
        self.assertEqual(arqs[0]["hunks"][0]["cabecalho"], "@@ -1,2 +1,2 @@ def f():")
        self.assertEqual(arqs[0]["hunks"][1]["linhas"], [{"tipo": " ", "antigo": 10, "novo": 10, "texto": "z"},
                                                         {"tipo": "+", "antigo": None, "novo": 11, "texto": "w"}])
        self.assertEqual(arqs[1]["hunks"][0]["linhas"], [{"tipo": "+", "antigo": None, "novo": 1, "texto": "oi"}])

    def test_texto_que_nao_e_diff(self):
        self.assertEqual(sessao.parse_diff("só um log\nqualquer"), [])


class TestAbertura(Base):
    def test_primeira_abertura(self):
        doc = self.abrir().documento()
        self.assertEqual(doc, {"versao": 3, "rodada": 1, "enviado_em": None, "veredito": None, "comentario_geral": "",
                               "secoes": {}, "lido": {}, "decisoes": {}, "anotacoes": []})
        self.assertEqual(self.disco(), doc)

    def test_rodada_so_soma_depois_de_envio(self):
        self.abrir()
        self.assertEqual(self.abrir().documento()["rodada"], 1)
        enviado = self.abrir().enviar()
        self.assertEqual((enviado["rodada"], enviado["veredito"]), (1, "pendente"))
        doc = self.abrir().documento()
        self.assertEqual((doc["rodada"], doc["enviado_em"], doc["veredito"]), (2, None, None))
        self.assertEqual(self.abrir().documento()["rodada"], 2)

    def test_reabrir_mantem_o_que_foi_gravado(self):
        r = self.abrir()
        r.aprovar("resumo")
        r.anotar("a1", TEXTO)
        r.decidir(D1, {"opcao": "backlens"})
        r.comentario_geral("No geral, bom.")
        antes = r.documento()
        self.assertEqual(self.abrir().documento(), antes)

    def test_arquivo_da_versao_2_e_ignorado(self):
        velho = json.dumps({"versao": 2, "rodada": 4, "enviado_em": "x", "comentario_geral": "", "respostas": {}})
        (self.pasta / "respostas.json").write_text(velho)
        doc = self.abrir().documento()
        self.assertEqual((doc["versao"], doc["rodada"], doc["anotacoes"]), (3, 1, []))
        # o que não dá para ler não some: fica ao lado, para quem quiser recuperar
        self.assertEqual((self.pasta / "respostas.json.descartado").read_text(), velho)

    def test_arquivo_corrompido_comeca_do_zero(self):
        for lixo in ("{não é json", "[]", json.dumps({"versao": 3, "rodada": 1}),
                     json.dumps({"versao": 3, "rodada": 1, "enviado_em": None, "veredito": None, "comentario_geral": "",
                                 "secoes": {}, "lido": {}, "decisoes": {}, "anotacoes": [{"id": "a1"}]})):
            with self.subTest(lixo=lixo):
                (self.pasta / "respostas.json").write_text(lixo)
                self.assertEqual(self.abrir().documento()["rodada"], 1)


class TestSecoes(Base):
    def test_aprovar_e_desaprovar(self):
        r = self.abrir()
        em = r.aprovar(S1)
        h = next(s["hash"] for s in carregar(self.pasta)["secoes"] if s["id"] == S1)
        self.assertEqual(self.disco()["secoes"], {S1: {"estado": "aprovada", "hash": h, "em": em, "rodada": 1}})
        r.desaprovar(S1)
        self.assertEqual(self.disco()["secoes"], {})
        for sid in ("nao-existe", "inicio"):
            with self.assertRaises(KeyError):
                r.aprovar(sid)
            with self.assertRaises(KeyError):
                r.desaprovar(sid)

    def test_estado_na_rodada_1(self):
        r = self.abrir()
        r.aprovar("resumo")
        est = r.estado_secoes()
        self.assertEqual(list(est), SECOES)
        self.assertEqual(est["resumo"], {"estado": "aprovada", "mudou": False, "nova": False})
        self.assertEqual(est[S1], {"estado": "pendente", "mudou": False, "nova": False})

    def test_aprovacao_cai_quando_o_hash_muda(self):
        r = self.abrir()
        for s in SECOES:
            r.aprovar(s)
        r.enviar()
        self.rodada_2()
        r = self.abrir()
        est = r.estado_secoes()
        self.assertEqual(est[S1], {"estado": "pendente", "mudou": True, "nova": False})
        self.assertEqual(est[S2], {"estado": "aprovada", "mudou": False, "nova": False})
        self.assertEqual(est[NOVA], {"estado": "pendente", "mudou": False, "nova": True})
        self.assertEqual(set(self.disco()["secoes"]), {"resumo", S2, "decisoes"})
        # mudou e nova são fatos sobre o texto desde o último envio; quem escolhe o selo é a página (aprovada vence)
        r.aprovar(S1)
        r.aprovar(NOVA)
        self.assertEqual(r.estado_secoes()[S1], {"estado": "aprovada", "mudou": True, "nova": False})
        self.assertEqual(r.estado_secoes()[NOVA], {"estado": "aprovada", "mudou": False, "nova": True})
        r.desaprovar(S1)
        self.assertEqual(r.estado_secoes()[S1], {"estado": "pendente", "mudou": True, "nova": False})

    def test_secao_nao_aprovada_que_mudou(self):
        self.abrir().enviar()
        self.rodada_2()
        est = self.abrir().estado_secoes()
        self.assertEqual((est[S1]["mudou"], est[S2]["mudou"], est[NOVA]["nova"]), (True, False, True))


class TestAnotar(Base):
    def test_valida(self):
        sem = lambda *chaves: {k: v for k, v in TEXTO.items() if k not in chaves}  # noqa: E731
        secao = {"tipo": "comentario", "secao": S1, "texto": "x"}
        casos = {
            "tipo fora da lista": {**TEXTO, "tipo": "elogio"},
            "comentario sem texto": sem("texto"),
            "comentario com texto em branco": {**TEXTO, "texto": "  "},
            "pergunta sem texto": {**sem("texto"), "tipo": "pergunta"},
            "texto que não é texto": {**TEXTO, "texto": 5},
            "texto longo": {**TEXTO, "texto": "x" * 20_001},
            "riscar sem trecho": {"tipo": "riscar", "secao": S1},
            "sem secao": sem("secao"),
            "secao inexistente": {**TEXTO, "secao": "nao-existe"},
            "bloco fora do intervalo": {**TEXTO, "bloco": 6},
            "bloco negativo": {**TEXTO, "bloco": -1},
            "bloco que não é número": {**TEXTO, "bloco": "0"},
            "bloco booleano": {**TEXTO, "bloco": True},
            "bloco sem alvo": {**sem("trecho", "ancora")},
            "ancora em imagem": {**TEXTO, "bloco": 1},
            "ancora sem trecho": sem("trecho"),
            "ancora vazia": {**TEXTO, "ancora": {"de": 5, "ate": 5}},
            "ancora negativa": {**TEXTO, "ancora": {"de": -1, "ate": 5}},
            "ancora que não é objeto": {**TEXTO, "ancora": "15-18"},
            "trecho longo": {**TEXTO, "trecho": "x" * 4_001},
            "trecho sem bloco": {**secao, "trecho": "Vol"},
            "linhas em md": {**secao, "bloco": 0, "linhas": LINHAS},
            "linhas com lado errado": {**secao, "bloco": 4, "linhas": {**LINHAS, "lado": "meio"}},
            "linhas a partir de 0": {**secao, "bloco": 4, "linhas": {**LINHAS, "de": 0}},
            "linhas invertidas": {**secao, "bloco": 4, "linhas": {**LINHAS, "de": 20, "ate": 10}},
            "regiao fora de 0 a 1": {**secao, "bloco": 1, "regiao": {**REGIAO, "x": 1.2}},
            "regiao que passa da borda": {**secao, "bloco": 1, "regiao": {**REGIAO, "x": 0.8}},
            "regiao em md": {**secao, "bloco": 0, "regiao": REGIAO},
            "mais de um alvo": {**TEXTO, "linhas": LINHAS},
            "arquivo com ..": {**secao, "arquivo": "../x.py"},
            "arquivo absoluto": {**secao, "arquivo": "/etc/passwd"},
            "arquivo e bloco": {**secao, "arquivo": ARQ, "bloco": 4, "linhas": LINHAS},
            "arquivo com ancora": {**secao, "arquivo": ARQ, "trecho": "Vol", "ancora": {"de": 1, "ate": 4}},
            "arquivo com linhas de outro": {**secao, "arquivo": ARQ, "linhas": {**LINHAS, "arquivo": "outro.py"}},
            "joinha na seção inteira": {"tipo": "joinha", "secao": S1},
            "corpo que não é objeto": ["comentario"],
        }
        r = self.abrir()
        for nome, corpo in casos.items():
            with self.subTest(nome), self.assertRaises(ValueError):
                r.anotar("a1", corpo)
        with self.assertRaises(ValueError):
            r.anotar("Id Inválido", TEXTO)
        self.assertEqual(self.disco()["anotacoes"], [])

    def test_aceita(self):
        secao = {"tipo": "pergunta", "secao": S1, "texto": "x"}
        casos = {
            "texto em md": TEXTO,
            "texto em log": {**TEXTO, "secao": S2, "bloco": 2},
            "linhas em diff": {**secao, "bloco": 4, "linhas": LINHAS, "trecho": "<th>Volatility</th>"},
            "regiao em imagem": {**secao, "bloco": 1, "regiao": REGIAO},
            "a seção inteira": secao,
            "arquivo com linhas": {**secao, "arquivo": ARQ, "linhas": LINHAS},
            "arquivo inteiro": {**secao, "arquivo": "web/src/app/calc/calc.component.ts"},
            "na abertura": {**TEXTO, "secao": "inicio"},
            "riscar sem texto": {"tipo": "riscar", "secao": S1, "bloco": 0, "trecho": "Vol", "ancora": {"de": 15, "ate": 18}},
            "joinha": {"tipo": "joinha", "secao": S1, "bloco": 0, "trecho": "Vol", "ancora": {"de": 15, "ate": 18}},
        }
        r = self.abrir()
        for i, (nome, corpo) in enumerate(casos.items()):
            with self.subTest(nome):
                r.anotar(f"a{i}", corpo)
        self.assertEqual(len(self.disco()["anotacoes"]), len(casos))

    def test_formato_gravado(self):
        r = self.abrir()
        an = r.anotar("a1", TEXTO)
        self.assertEqual({k: v for k, v in an.items() if k != "conversa"}, {
            "id": "a1", "tipo": "comentario", "secao": S1, "bloco": 0, "arquivo": None,
            "trecho": "Vol", "ancora": {"de": 15, "ate": 18}})
        self.assertEqual(self.disco()["anotacoes"], [an])
        modal = r.anotar("a2", {"tipo": "comentario", "secao": S1, "arquivo": ARQ, "linhas": LINHAS, "texto": "x",
                                "campo_estranho": 1})
        self.assertEqual({k: v for k, v in modal.items() if k != "conversa"}, {
            "id": "a2", "tipo": "comentario", "secao": S1, "bloco": None, "arquivo": ARQ, "linhas": LINHAS})

    def test_conversa(self):
        r = self.abrir()
        c = r.anotar("a1", TEXTO)["conversa"]
        self.assertEqual([(m["de"], m["texto"], m["rodada"]) for m in c], [("dono", "Por quê?", 1)])
        self.assertTrue(c[0]["em"])
        c = r.anotar("a1", {**TEXTO, "texto": "Melhor: por quê?"})["conversa"]  # mesma rodada: substitui
        self.assertEqual([m["texto"] for m in c], ["Melhor: por quê?"])
        j = {"tipo": "joinha", "secao": S1, "bloco": 0, "trecho": "Vol", "ancora": {"de": 15, "ate": 18}}
        self.assertEqual(r.anotar("j1", j)["conversa"], [])
        self.assertEqual(len(r.anotar("j1", {**j, "texto": "boa"})["conversa"]), 1)
        self.assertEqual(r.anotar("j1", j)["conversa"], [])  # apagar o texto tira a mensagem da rodada
        r.enviar()
        self.replicas({"rodada": 1, "replicas": {"a1": {"estado": "respondido", "texto": "Porque o card pede."}}})
        r = self.abrir()
        c = r.anotar("a1", {"tipo": "comentario", "texto": "Entendi, mas troque."})["conversa"]  # depois do agente: nova
        self.assertEqual([(m["de"], m["rodada"]) for m in c], [("dono", 1), ("agente", 2), ("dono", 2)])
        c = r.anotar("a1", {"tipo": "comentario", "texto": "Troque, por favor."})["conversa"]
        self.assertEqual([m["texto"] for m in c], ["Melhor: por quê?", "Porque o card pede.", "Troque, por favor."])

    def test_mensagem_de_rodada_antiga_nao_e_reescrita(self):
        r = self.abrir()
        r.anotar("a1", TEXTO)
        r.enviar()
        c = self.abrir().anotar("a1", {"tipo": "comentario", "texto": "Ainda vale."})["conversa"]  # agente não respondeu
        self.assertEqual([(m["texto"], m["rodada"]) for m in c], [("Por quê?", 1), ("Ainda vale.", 2)])

    def test_alvo_nao_muda_na_atualizacao(self):
        r = self.abrir()
        r.anotar("a1", {**TEXTO, "bloco": 5})
        r.enviar()
        self.rodada_2()
        (self.pasta / "review.md").write_text("# T\n\n## Outra\n\ntexto\n", encoding="utf-8")  # a seção sumiu
        r = self.abrir()
        an = r.anotar("a1", {"tipo": "pergunta", "secao": "outra", "bloco": 0, "texto": "E agora?"})
        self.assertEqual((an["tipo"], an["secao"], an["bloco"], an["trecho"]), ("pergunta", S1, 5, "Vol"))
        with self.assertRaises(ValueError):
            r.anotar("a1", {"tipo": "pergunta", "texto": ""})

    def test_remover(self):
        r = self.abrir()
        r.anotar("a1", TEXTO)
        r.remover_anotacao("a1")
        self.assertEqual(self.disco()["anotacoes"], [])
        with self.assertRaises(KeyError):
            r.remover_anotacao("a1")

    def test_limite_de_anotacoes(self):
        r = self.abrir()
        with patch.object(sessao, "MAX_ANOTACOES", 2):
            r.anotar("a1", TEXTO)
            r.anotar("a2", TEXTO)
            with self.assertRaises(ValueError):
                r.anotar("a3", TEXTO)
            r.anotar("a2", {**TEXTO, "texto": "editar ainda pode"})
        self.assertEqual(sessao.MAX_ANOTACOES, 500)


class TestReplicas(Base):
    def enviado(self) -> None:
        r = self.abrir()
        r.anotar("a1", TEXTO)
        r.enviar()

    def test_sem_arquivo(self):
        self.assertEqual(conferir_replicas(self.pasta), [])
        self.enviado()
        self.assertEqual(conferir_replicas(self.pasta), [])

    def test_junta_sem_duplicar_e_substitui(self):
        self.enviado()
        self.replicas({"rodada": 1, "replicas": {"a1": {"estado": "feito", "texto": "Passou a aparar.", "commit": "9f8e7d6"}}})
        self.assertEqual(conferir_replicas(self.pasta), [])
        c = self.abrir().documento()["anotacoes"][0]["conversa"]
        self.assertEqual(len(c), 2)
        self.assertEqual({k: v for k, v in c[1].items() if k != "em"},
                         {"de": "agente", "estado": "feito", "texto": "Passou a aparar.", "commit": "9f8e7d6", "rodada": 2})
        em = c[1]["em"]
        c = self.abrir().documento()["anotacoes"][0]["conversa"]  # reabrir sem envio: mesma rodada, mesma réplica
        self.assertEqual((len(c), c[1]["em"]), (2, em))
        self.replicas({"rodada": 1, "replicas": {"a1": {"estado": "pendente", "texto": "Fica para depois."}}})
        c = self.abrir().documento()["anotacoes"][0]["conversa"]
        self.assertEqual(len(c), 2)
        self.assertEqual((c[1]["estado"], c[1]["texto"], "commit" in c[1]), ("pendente", "Fica para depois.", False))

    def test_recusadas(self):
        self.enviado()
        ok = {"estado": "feito", "texto": "ok"}
        casos = {
            "replicas.json: JSON inválido": "{não é json",
            "replicas.json: precisa ser um objeto": [],
            "rodada: é 2": {"rodada": 2, "replicas": {"a1": ok}},
            "rodada: é None": {"replicas": {"a1": ok}},
            "replicas: precisa ser um objeto": {"rodada": 1, "replicas": []},
            "replicas.zz: anotação não existe": {"rodada": 1, "replicas": {"zz": ok}},
            "replicas.a1: precisa ser um objeto": {"rodada": 1, "replicas": {"a1": "feito"}},
            "replicas.a1.estado: use feito, respondido ou pendente": {"rodada": 1, "replicas": {"a1": {**ok, "estado": "talvez"}}},
            "replicas.a1.texto: obrigatório": {"rodada": 1, "replicas": {"a1": {**ok, "texto": " "}}},
            "replicas.a1.texto: no máximo": {"rodada": 1, "replicas": {"a1": {**ok, "texto": "x" * 20_001}}},
            "replicas.a1.commit: de 7 a 40 hexadecimais": {"rodada": 1, "replicas": {"a1": {**ok, "commit": "zzzzzzz"}}},
        }
        antes = (self.pasta / "respostas.json").read_text()
        for erro, conteudo in casos.items():
            with self.subTest(erro):
                self.replicas(conteudo)
                erros = conferir_replicas(self.pasta)
                self.assertTrue(any(erro in e for e in erros), erros)
                with self.assertRaises(ErroSessao) as ctx:
                    self.abrir()
                self.assertEqual(ctx.exception.erros, erros)
        self.assertEqual((self.pasta / "respostas.json").read_text(), antes)  # recusar não grava nada

    def test_replica_na_primeira_rodada_e_erro(self):
        self.replicas({"rodada": 0, "replicas": {}})
        self.assertEqual(conferir_replicas(self.pasta), ["replicas.json: não há rodada anterior para responder"])

    def test_rodada_explicita(self):
        self.enviado()
        self.replicas({"rodada": 1, "replicas": {}})
        self.assertEqual(conferir_replicas(self.pasta, 2), [])
        self.assertNotEqual(conferir_replicas(self.pasta, 3), [])


class TestVeredito(Base):
    def test_aprovada(self):
        r = self.abrir()
        self.tudo_aprovado(r)
        r.anotar("j1", {"tipo": "joinha", "secao": S1, "bloco": 0, "trecho": "Vol", "ancora": {"de": 15, "ate": 18}})
        doc = r.enviar()
        self.assertEqual(doc["veredito"], "aprovada")  # joinha nunca é pedido
        self.assertTrue(doc["enviado_em"])
        self.assertEqual(self.disco(), doc)

    def test_mudancas(self):
        r = self.abrir()
        self.tudo_aprovado(r)
        r.anotar("a1", TEXTO)
        self.assertEqual(r.enviar()["veredito"], "mudancas")

    def test_riscar_sem_texto_e_pedido_aberto(self):
        r = self.abrir()
        self.tudo_aprovado(r)
        r.anotar("r1", {"tipo": "riscar", "secao": S1, "bloco": 0, "trecho": "Vol", "ancora": {"de": 15, "ate": 18}})
        self.assertEqual(r.enviar()["veredito"], "mudancas")

    def test_pendente(self):
        r = self.abrir()
        self.tudo_aprovado(r)
        r.desaprovar(S2)
        self.assertEqual(r.enviar()["veredito"], "pendente")
        r = self.abrir()
        r.aprovar(S2)
        r.desfazer_decisao(D2)
        self.assertEqual(r.enviar()["veredito"], "pendente")

    def test_pedido_respondido_nao_esta_aberto(self):
        r = self.abrir()
        self.tudo_aprovado(r)
        r.anotar("a1", TEXTO)
        r.enviar()
        self.replicas({"rodada": 1, "replicas": {"a1": {"estado": "feito", "texto": "Feito."}}})
        r = self.abrir()
        self.assertEqual(r.enviar()["veredito"], "aprovada")
        self.replicas({"rodada": 2, "replicas": {}})
        r = self.abrir()
        r.anotar("a1", {"tipo": "comentario", "texto": "Ainda não."})  # o dono respondeu: abre de novo
        self.assertEqual(r.enviar()["veredito"], "mudancas")

    def test_enviar_grava_lido(self):
        doc = self.abrir().enviar()
        self.assertEqual(doc["lido"], {s["id"]: s["hash"] for s in carregar(self.pasta)["secoes"]})


class TestDecidir(Base):
    def test_opcao_e_texto(self):
        r = self.abrir()
        em = r.decidir(D1, {"opcao": "quantfolio"})
        self.assertEqual(self.disco()["decisoes"][D1], {"opcao": "quantfolio", "texto": "", "em": em, "rodada": 1})
        r.decidir(D1, {"texto": "Nenhum dos três."})
        self.assertEqual((self.disco()["decisoes"][D1]["opcao"], self.disco()["decisoes"][D1]["texto"]),
                         (None, "Nenhum dos três."))
        r.desfazer_decisao(D1)
        self.assertEqual(self.disco()["decisoes"], {})

    def test_recusa(self):
        r = self.abrir()
        for corpo in ({"opcao": "nao-existe"}, {}, {"texto": "  "}, {"texto": "x" * 20_001}, {"opcao": 3}, "quantfolio"):
            with self.subTest(corpo=corpo), self.assertRaises(ValueError):
                r.decidir(D1, corpo)
        with self.assertRaises(KeyError):
            r.decidir("nao-existe", {"opcao": "a"})
        with self.assertRaises(KeyError):
            r.desfazer_decisao("nao-existe")
        self.assertEqual(self.disco()["decisoes"], {})


class TestGravacao(Base):
    def test_comentario_geral(self):
        r = self.abrir()
        r.comentario_geral("No geral, bom.")
        self.assertEqual(self.disco()["comentario_geral"], "No geral, bom.")
        for ruim in (5, "x" * 20_001):
            with self.assertRaises(ValueError):
                r.comentario_geral(ruim)

    def test_escrita_atomica(self):
        r = self.abrir()
        r.aprovar("resumo")
        antes = (self.pasta / "respostas.json").read_text()
        with patch.object(sessao.os, "replace", side_effect=OSError("disco cheio")):
            with self.assertRaises(OSError):
                r.aprovar(S1)
        self.assertEqual((self.pasta / "respostas.json").read_text(), antes)
        self.assertEqual([p.name for p in self.pasta.glob("respostas*.tmp")], [])


class TestSchema(Base):
    """O schema publicado para quem lê a saída não é usado em runtime: este teste o mantém igual ao código."""

    def test_bate_com_o_documento_gravado(self):
        schema = json.loads((FIXTURE.parent.parent / "schema" / "respostas.v3.json").read_text(encoding="utf-8"))
        r = self.abrir()
        self.assertEqual(schema["required"], list(r.documento()))
        self.assertEqual(set(schema["properties"]), set(r.documento()))
        self.assertEqual(schema["properties"]["versao"], {"const": sessao.VERSAO})
        self.assertEqual(schema["properties"]["anotacoes"]["maxItems"], sessao.MAX_ANOTACOES)
        defs = schema["$defs"]
        self.assertEqual(defs["anotacao"]["properties"]["tipo"]["enum"], list(sessao.TIPOS_ANOTACAO))
        self.assertEqual(defs["mensagem"]["properties"]["estado"]["enum"], list(sessao.ESTADOS_REPLICA))
        r.aprovar("resumo")
        r.decidir(D1, {"opcao": "quantfolio"})
        an = r.anotar("a1", TEXTO)
        r.anotar("a2", {"tipo": "comentario", "secao": S1, "arquivo": ARQ, "linhas": LINHAS, "texto": "x"})
        r.anotar("a3", {"tipo": "comentario", "secao": S1, "bloco": 1, "regiao": REGIAO, "texto": "x"})
        doc = r.enviar()
        chaves = set().union(*(a.keys() for a in doc["anotacoes"]))
        self.assertEqual(chaves, set(defs["anotacao"]["properties"]))
        self.assertEqual(set(defs["anotacao"]["required"]), {"id", "tipo", "secao", "bloco", "arquivo", "conversa"})
        self.assertEqual(set(doc["secoes"]["resumo"]), set(defs["aprovacao"]["required"]))
        self.assertEqual(set(doc["decisoes"][D1]), set(defs["decisao"]["required"]))
        self.assertEqual(set(an["conversa"][0]), set(defs["mensagem"]["required"]))


if __name__ == "__main__":
    unittest.main()
