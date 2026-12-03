import os
import shutil
import tempfile
import unittest
from pathlib import Path

from documento import carregar, conferir, slug
from sessao import ErroSessao

FIXTURE = Path(__file__).resolve().parent.parent / "fixtures" / "sessao-exemplo"
S1 = "a1b2c3d-cabecalho-da-tabela-de-estatisticas"
S2 = "d4e5f6a-calculadora-de-letf-guarda-o-estado-na-url"


class Base(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.pasta = Path(self._tmp.name) / "s"
        shutil.copytree(FIXTURE, self.pasta)

    def tearDown(self):
        self._tmp.cleanup()

    def texto(self) -> str:
        return (self.pasta / "review.md").read_text(encoding="utf-8")

    def escrever(self, texto: str) -> None:
        (self.pasta / "review.md").write_text(texto, encoding="utf-8")

    def corpo(self, corpo: str, cabecalho: str = "") -> list[str]:
        """Documento mínimo com `corpo` na única seção (o corpo começa na linha 5); devolve os erros."""
        self.escrever(f"{cabecalho}# Título\n\n## Seção\n\n{corpo}\n")
        return conferir(self.pasta)

    def bloco(self, corpo: str) -> dict:
        self.assertEqual(self.corpo(corpo), [])
        return carregar(self.pasta)["secoes"][0]["blocos"][0]

    def assertErro(self, erros: list[str], trecho: str) -> None:
        self.assertTrue(any(trecho in e for e in erros), f"faltou {trecho!r} em {erros}")


class TestEstrutura(Base):
    def test_fixture_confere(self):
        self.assertEqual(conferir(self.pasta), [])

    def test_carrega_titulo_cabecalho_secoes(self):
        d = carregar(self.pasta)
        self.assertEqual(d["titulo"], "Tabela de estatísticas legível e calculadora de LETF com estado na URL")
        self.assertEqual(d["cabecalho"], {
            "repositorio": "/tmp", "alvo": "develop..feat/b110-estatisticas", "patch": "evidencias/alvo.diff",
            "veredito": "aprovar depois de conferir a tabela em 390 px"})
        self.assertEqual([s["id"] for s in d["secoes"]], ["resumo", S1, S2, "decisoes"])
        self.assertEqual(d["secoes"][1]["titulo"], "a1b2c3d Cabeçalho da tabela de estatísticas")
        self.assertEqual(d["secoes"][1]["subtitulos"], [{"id": f"{S1}--conferir", "titulo": "Conferir"}])
        self.assertEqual(d["secoes"][0]["subtitulos"], [])

    def test_subtitulos_so_com_tres_cerquilhas(self):
        self.assertEqual(self.corpo("### Um\n\n#### Dois\n\n### Um\n\ntexto"), [])
        s = carregar(self.pasta)["secoes"][0]
        self.assertEqual(s["subtitulos"], [{"id": "secao--um", "titulo": "Um"}, {"id": "secao--um-2", "titulo": "Um"}])
        self.assertIn("#### Dois", s["blocos"][0]["texto"])

    def test_abertura_fica_fora_das_secoes(self):
        d = carregar(self.pasta)
        self.assertEqual([b["tipo"] for b in d["abertura"]], ["md"])
        self.assertIn("Duas entregas", d["abertura"][0]["texto"])
        self.assertNotIn("inicio", [s["id"] for s in d["secoes"]])
        self.assertNotIn("Duas entregas", d["secoes"][0]["blocos"][0]["texto"])

    def test_ids(self):
        self.assertEqual(slug("a1b2c3 Normaliza o e-mail"), "a1b2c3-normaliza-o-e-mail")
        self.assertEqual(slug("Ação: é ÚTIL?"), "acao-e-util")
        self.assertEqual(slug("!!!"), "")
        self.assertEqual(len(slug("x" * 100)), 64)
        self.escrever("# T\n\n## Igual\n\n## Igual\n\n## ---\n\n## Início\n\n## " + "x" * 100 + "\n\n## " + "x" * 100 + "\n")
        ids = [s["id"] for s in carregar(self.pasta)["secoes"]]
        self.assertEqual(ids[:4], ["igual", "igual-2", "secao-3", "inicio-2"])  # "inicio" é a abertura
        self.assertEqual(ids[4], "x" * 64)
        self.assertEqual(ids[5], "x" * 62 + "-2")

    def test_titulo_com_cerquilha_de_fechamento_e_recuo(self):
        self.escrever("# Título #\n\n ## Seção ##\n\ntexto\n")
        d = carregar(self.pasta)
        self.assertEqual((d["titulo"], d["secoes"][0]["titulo"]), ("Título", "Seção"))

    def test_cabecalho_dentro_de_bloco_de_codigo_nao_conta(self):
        self.assertEqual(self.corpo("```md\n# não é título\n## não é seção\n```\n\n~~~\n## nem esta\n~~~"), [])
        d = carregar(self.pasta)
        self.assertEqual(len(d["secoes"]), 1)
        self.assertIn("## não é seção", d["secoes"][0]["blocos"][0]["texto"])

    def test_um_so_titulo(self):
        self.escrever("## Seção\n\ntexto\n")
        self.assertErro(conferir(self.pasta), "review.md: falta o título")
        self.escrever("# Um\n\n## Seção\n\n# Dois\n")
        self.assertErro(conferir(self.pasta), "linha 5: só um título")
        self.escrever("# Um\n\ntexto\n")
        self.assertErro(conferir(self.pasta), "review.md: precisa de ao menos uma seção")
        self.escrever("texto solto\n\n# Um\n\n## Seção\n")
        self.assertErro(conferir(self.pasta), "linha 1: texto antes do título")
        self.escrever("# Um\n\n##\n")
        self.assertErro(conferir(self.pasta), "linha 3: cabeçalho sem título")

    def test_arquivo_ausente_ou_ilegivel(self):
        (self.pasta / "review.md").unlink()
        self.assertEqual(conferir(self.pasta), ["review.md: não existe"])
        (self.pasta / "review.md").write_bytes(b"# T\n\n## S\n\n\xff\xfe\n")
        self.assertEqual(conferir(self.pasta), ["review.md: precisa ser UTF-8"])

    def test_carregar_levanta_com_todos_os_erros(self):
        self.corpo("![x](evidencias/nada.png)\n\n[a](../x.py)")
        with self.assertRaises(ErroSessao) as ctx:
            carregar(self.pasta)
        self.assertEqual(len(ctx.exception.erros), 2)

    def test_crlf_e_bom(self):
        esperado = carregar(self.pasta)
        (self.pasta / "review.md").write_bytes(b"\xef\xbb\xbf" + self.texto().replace("\n", "\r\n").encode("utf-8"))
        self.assertEqual(conferir(self.pasta), [])
        self.assertEqual(carregar(self.pasta), esperado)


class TestFrontMatter(Base):
    def test_sem_front_matter(self):
        self.assertEqual(self.corpo("texto"), [])
        d = carregar(self.pasta)
        self.assertEqual(d["cabecalho"], {"repositorio": None, "alvo": None, "patch": None, "veredito": None})
        self.assertEqual((d["arquivos"], d["patch"]), ([], {}))

    def test_chave_desconhecida_e_formato(self):
        self.assertErro(self.corpo("t", "---\nautor: fulano\n---\n"), "linha 2: chave 'autor' não vale no front matter")
        self.assertErro(self.corpo("t", "---\nalvo sem valor\n---\n"), "linha 2: use chave: valor")
        self.assertErro(self.corpo("t", "---\nalvo: a\nalvo: b\n---\n"), "linha 3: chave 'alvo' repetida")
        self.assertErro(self.corpo("t", "---\nalvo: a\n"), "linha 1: front matter sem fechamento")

    def test_repositorio(self):
        self.assertErro(self.corpo("t", "---\nrepositorio: relativo/x\n---\n"), "cabecalho.repositorio:")
        self.assertErro(self.corpo("t", "---\nrepositorio: /nao/existe/mesmo\n---\n"), "cabecalho.repositorio:")
        self.assertEqual(self.corpo("t", f"---\nrepositorio: {self.pasta}\n---\n"), [])

    def test_valor_com_dois_pontos(self):
        self.assertEqual(self.corpo("t", "---\nalvo: a:b: c\n---\n"), [])
        self.assertEqual(carregar(self.pasta)["cabecalho"]["alvo"], "a:b: c")

    def test_patch_do_cabecalho(self):
        self.assertErro(self.corpo("t", "---\npatch: ../review.md\n---\n"), "cabecalho.patch: fora de evidencias/")
        self.assertErro(self.corpo("t", "---\npatch: evidencias/nada.diff\n---\n"), "cabecalho.patch: não existe")
        (self.pasta / "evidencias" / "grande.diff").write_bytes(b"x" * 5_000_001)
        self.assertErro(self.corpo("t", "---\npatch: evidencias/grande.diff\n---\n"), "cabecalho.patch: acima de 5 MB")

    def test_limites_do_cabecalho(self):
        self.assertErro(self.corpo("t", f"---\nalvo: {'a' * 121}\n---\n"), "cabecalho.alvo: no máximo 120 caracteres")
        self.assertErro(self.corpo("t", f"---\nveredito: {'a' * 161}\n---\n"),
                        "cabecalho.veredito: no máximo 160 caracteres")
        self.assertEqual(self.corpo("t", f"---\nalvo: {'a' * 120}\nveredito: {'a' * 160}\n---\n"), [])


class TestBlocos(Base):
    def test_blocos_da_fixture(self):
        d = carregar(self.pasta)
        self.assertEqual([[b["tipo"] for b in s["blocos"]] for s in d["secoes"]], [
            ["md"],
            ["md", "imagem", "imagem", "antes_depois", "diff", "md"],
            ["md", "diff", "log", "imagem", "md"],
            ["md", "decidir", "decidir"]])
        b = d["secoes"][1]["blocos"]
        self.assertEqual(b[1], {"tipo": "imagem", "arquivo": "evidencias/b110-1440-claro.svg",
                                "legenda": "Tabela de estatísticas, 1440, claro"})
        self.assertEqual(b[3], {"tipo": "antes_depois", "antes": "evidencias/antes.svg",
                                "depois": "evidencias/depois.svg", "legenda": "Cabeçalho da tabela, 1440, claro"})
        self.assertEqual((b[4]["arquivo"], b[4]["legenda"]), ("evidencias/stats.diff", "O cabeçalho, linha a linha"))
        self.assertTrue(b[4]["arquivos_diff"][0]["hunks"])
        self.assertTrue(b[5]["texto"].startswith("### Conferir"))
        c = d["secoes"][2]["blocos"]
        self.assertTrue(c[1]["texto"].startswith("diff --git a/web/src/app/calc/letf-url.ts"))
        self.assertEqual(c[1]["arquivos_diff"][0]["arquivo"], "web/src/app/calc/letf-url.ts")
        self.assertEqual(c[1]["arquivos_diff"][0]["hunks"][0]["linhas"][0]["novo"], 4)
        self.assertEqual(c[2], {"tipo": "log", "arquivo": "evidencias/make-test.log", "legenda": "make test e make lint"})

    def test_bloco_de_codigo_comum_fica_no_texto(self):
        b = self.bloco("antes\n\n```py\nprint(1)\n```\n\ndepois")
        self.assertEqual(b, {"tipo": "md", "texto": "antes\n\n```py\nprint(1)\n```\n\ndepois"})

    def test_diff_sem_cabecalho_fica_como_texto_cru(self):
        b = self.bloco("```diff\n-velho\n+novo\n```")
        self.assertEqual(b, {"tipo": "diff", "texto": "-velho\n+novo", "arquivos_diff": []})

    def test_bloco_sem_fechamento(self):
        self.assertEqual(self.corpo(":::antes-depois\nantes: evidencias/antes.svg"),
                         ["linha 5: bloco :::antes-depois sem fechamento"])
        self.assertEqual(self.corpo("```py\nprint(1)"), ["linha 5: bloco de código sem fechamento"])
        self.assertEqual(self.corpo("texto\n\n:::"), ["linha 7: ':::' sem bloco aberto"])

    def test_bloco_sem_fechamento_nao_engole_a_secao_seguinte(self):
        self.assertEqual(self.corpo(":::log\narquivo: evidencias/make-test.log\n\n## Outra\n\ntexto"),
                         ["linha 5: bloco :::log sem fechamento"])

    def test_bloco_desconhecido(self):
        self.assertErro(self.corpo(":::grafico\nx: 1\n:::"), "linha 5: bloco :::grafico desconhecido")
        self.assertErro(self.corpo(":::log\narquivo: evidencias/make-test.log\ncor: azul\n:::"),
                        "linha 7: chave 'cor' não vale em :::log")
        self.assertErro(self.corpo(":::log\nsem dois pontos\n:::"), "linha 6: use chave: valor")

    def test_imagem_no_meio_do_paragrafo(self):
        self.assertErro(self.corpo("Veja ![x](evidencias/antes.svg) aqui."), "linha 5: imagem precisa ficar sozinha na linha")
        self.assertEqual(self.corpo("Escreva `![legenda](evidencias/x.png)` sozinha na linha."), [])

    def test_evidencia(self):
        casos = {
            "![x](evidencias/make-test.log)": "secoes[0].blocos[0].arquivo: extensão não aceita para imagem",
            "![x](evidencias/nada.png)": "secoes[0].blocos[0].arquivo: não existe",
            "![x](evidencias/../review.md)": "secoes[0].blocos[0].arquivo: fora de evidencias/",
            "![x](http://exemplo.com/a.png)": "secoes[0].blocos[0].arquivo: fora de evidencias/",
            "texto\n\n:::antes-depois\nantes: evidencias/antes.svg\n:::": "secoes[0].blocos[1].depois: obrigatório",
            ":::video\narquivo: evidencias/antes.svg\n:::": "secoes[0].blocos[0].arquivo: extensão não aceita para video",
            ":::log\nlegenda: sem arquivo\n:::": "secoes[0].blocos[0].arquivo: obrigatório",
        }
        for corpo, erro in casos.items():
            with self.subTest(corpo=corpo):
                self.assertEqual(self.corpo(corpo), [erro])

    def test_evidencia_na_abertura(self):
        self.escrever("# T\n\n![x](evidencias/nada.png)\n\n## S\n")
        self.assertEqual(conferir(self.pasta), ["abertura.blocos[0].arquivo: não existe"])

    def test_symlink_para_fora(self):
        fora = Path(self._tmp.name) / "fora.png"
        fora.write_bytes(b"x")
        os.symlink(fora, self.pasta / "evidencias" / "link.png")
        self.assertEqual(self.corpo("![x](evidencias/link.png)"), ["secoes[0].blocos[0].arquivo: fora de evidencias/"])

    def test_video_e_log_grande(self):
        (self.pasta / "evidencias" / "tela.mp4").write_bytes(b"x")
        self.assertEqual(self.bloco(":::video\narquivo: evidencias/tela.mp4\n:::"),
                         {"tipo": "video", "arquivo": "evidencias/tela.mp4"})
        (self.pasta / "evidencias" / "grande.log").write_bytes(b"x" * 1_000_001)
        self.assertEqual(self.corpo(":::log\narquivo: evidencias/grande.log\n:::"),
                         ["secoes[0].blocos[0].arquivo: acima de 1 MB"])

    def test_limites(self):
        (self.pasta / "review.md").write_bytes(b"# T\n\n## S\n\n" + b"x" * 1_000_000)
        self.assertEqual(conferir(self.pasta), ["review.md: acima de 1 MB"])
        self.assertEqual(self.corpo(f"![{'a' * 121}](evidencias/antes.svg)"),
                         ["secoes[0].blocos[0].legenda: no máximo 120 caracteres"])
        self.assertEqual(self.corpo(f":::log\narquivo: evidencias/make-test.log\nlegenda: {'a' * 121}\n:::"),
                         ["secoes[0].blocos[0].legenda: no máximo 120 caracteres"])
        self.assertEqual(self.corpo(f":::decidir\n{'a' * 161}\n- [ ] um\n- [ ] dois\n:::"),
                         ["secoes[0].blocos[0].pergunta: no máximo 160 caracteres"])
        self.assertEqual(self.corpo(f":::decidir\nPergunta?\n{'a' * 601}\n- [ ] um\n- [ ] dois\n:::"),
                         ["secoes[0].blocos[0].contexto: no máximo 600 caracteres"])


class TestDecidir(Base):
    def test_fixture(self):
        d1, d2 = carregar(self.pasta)["secoes"][3]["blocos"][1:]
        self.assertEqual(d1, {
            "tipo": "decidir", "id": "nome-do-produto", "pergunta": "Nome do produto",
            "contexto": "Domínio `.com` livre e sem marca registrada parecida nas três.",
            "opcoes": [  # a recomendada sobe; as outras ficam na ordem escrita
                {"id": "quantfolio", "rotulo": "Quantfolio", "detalhe": "Curto; diz o público.", "recomendada": True},
                {"id": "backlens", "rotulo": "Backlens", "detalhe": "Foca no backtest."},
                {"id": "allocately", "rotulo": "Allocately", "detalhe": "Foca em alocação; mais longo."}]})
        self.assertEqual(d2["id"], "subir-o-limite-de-portfolios-por-backtest-de-5-para-10")
        self.assertEqual(d2["opcoes"], [
            {"id": "nao-manter-5", "rotulo": "Não, manter 5"},
            {"id": "sim-10-para-pro-e-20-para-pro", "rotulo": "Sim, 10 para Pro e 20 para Pro+",
             "detalhe": "Muda contrato e engine."}])

    def test_numero_de_opcoes(self):
        self.assertEqual(self.corpo(":::decidir\nPergunta?\n- [ ] só uma\n:::"),
                         ["secoes[0].blocos[0].opcoes: de 2 a 9 opções"])
        dez = "\n".join(f"- [ ] opção {i}" for i in range(10))
        self.assertEqual(self.corpo(f":::decidir\nPergunta?\n{dez}\n:::"), ["secoes[0].blocos[0].opcoes: de 2 a 9 opções"])

    def test_recomendada(self):
        base = ":::decidir\nPergunta?\n- [ ] Um\n- [ ] Dois\n"
        self.assertEqual(self.corpo(base + "Recomendada: três\n:::"),
                         ["linha 9: 'Recomendada' precisa repetir o rótulo de uma opção"])
        self.assertEqual(self.corpo(base + "Recomendada: um\nRecomendada: dois\n:::"),
                         ["linha 10: no máximo uma 'Recomendada'"])
        self.assertEqual(self.corpo(base + "Recomendada: dois\n:::"), [])  # compara pelo slug: caixa e acento não contam
        self.assertEqual([o["id"] for o in carregar(self.pasta)["secoes"][0]["blocos"][0]["opcoes"]], ["dois", "um"])

    def test_formato(self):
        self.assertEqual(self.corpo(":::decidir\n- [ ] Um\n- [ ] Dois\n:::"),
                         ["secoes[0].blocos[0].pergunta: obrigatório"])
        self.assertEqual(self.corpo(":::decidir\nPergunta?\n- [ ] Um\n- [ ] um\n:::"),
                         ["linha 8: opção repetida ('um')"])
        self.assertEqual(self.corpo(":::decidir\nPergunta?\n- [ ] Um\ntexto perdido\n- [ ] Dois\n:::"),
                         ["linha 8: depois das opções só vale 'Recomendada: <rótulo>'"])

    def test_perguntas_iguais_ganham_sufixo(self):
        um = ":::decidir\nPergunta?\n- [ ] Um\n- [ ] Dois\n:::"
        self.assertEqual(self.corpo(f"{um}\n\n{um}"), [])
        self.assertEqual([b["id"] for b in carregar(self.pasta)["secoes"][0]["blocos"]], ["pergunta", "pergunta-2"])


class TestLinks(Base):
    def test_aceitos(self):
        self.assertEqual(self.corpo(
            "[a](http://x.y) [b](https://x.y/z?q=1) [c](#secao) [d](a/b.py) [e](a/b.py:42) [f](a/b.py:10-20)\n"
            "[g](<docs/guia rapido.md:3>) e a sintaxe `[x](../fora.py)` em código."), [])

    def test_recusados(self):
        for destino in ("../x.py", "a/../../x.py", "/etc/passwd", "javascript:alert(1)", "mailto:a@b.c",
                        "a/b.py:0", "a/b.py:20-10", "a/b.py:abc"):
            with self.subTest(destino=destino):
                erros = self.corpo(f"texto\n\nVeja [aqui]({destino}).")
                self.assertEqual(len(erros), 1, erros)
                self.assertErro(erros, "linha 7: link ")
        self.assertEqual(self.corpo("[r](#nao-existe)"), ["linha 5: link '#nao-existe' não aponta para uma seção"])

    def test_link_dentro_de_bloco_de_codigo_nao_conta(self):
        self.assertEqual(self.corpo("```md\n[x](../fora.py)\n```"), [])


class TestPatch(Base):
    def test_arquivos_do_patch(self):
        d = carregar(self.pasta)
        self.assertEqual(d["arquivos"], [
            {"caminho": "web/src/app/backtest/results/stats-table.html", "adicoes": 2, "remocoes": 1},
            {"caminho": "web/src/app/calc/letf-url.ts", "adicoes": 13, "remocoes": 0},
            {"caminho": "docs/calculadoras.md", "adicoes": 1, "remocoes": 1}])
        self.assertEqual(list(d["patch"]), [a["caminho"] for a in d["arquivos"]])
        self.assertEqual(d["patch"]["docs/calculadoras.md"][0]["cabecalho"], "@@ -1,5 +1,5 @@")

    def test_patch_com_renomeado_binario_e_espaco(self):
        (self.pasta / "evidencias" / "alvo.diff").write_text(
            "diff --git a/docs/a.md b/docs/b.md\nsimilarity index 100%\nrename from docs/a.md\nrename to docs/b.md\n"
            "diff --git a/img/logo.png b/img/logo.png\nindex 1234567..89abcde 100644\n"
            "Binary files a/img/logo.png and b/img/logo.png differ\n"
            "diff --git a/docs/guia rapido.md b/docs/guia rapido.md\nindex 1111111..2222222 100644\n"
            "--- a/docs/guia rapido.md\t\n+++ b/docs/guia rapido.md\t\n@@ -1,2 +1,2 @@\n # Guia\n-velho\n+novo\n"
            "diff --git a/velho.txt b/velho.txt\ndeleted file mode 100644\nindex 3333333..0000000\n"
            "--- a/velho.txt\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-a\n-b\n", encoding="utf-8")
        self.assertEqual(self.corpo("t", "---\npatch: evidencias/alvo.diff\n---\n"), [])
        d = carregar(self.pasta)
        self.assertEqual(d["arquivos"], [
            {"caminho": "docs/b.md", "adicoes": 0, "remocoes": 0},
            {"caminho": "img/logo.png", "adicoes": 0, "remocoes": 0},
            {"caminho": "docs/guia rapido.md", "adicoes": 1, "remocoes": 1},
            {"caminho": "velho.txt", "adicoes": 0, "remocoes": 2}])
        self.assertEqual((d["patch"]["docs/b.md"], d["patch"]["img/logo.png"]), ([], []))
        self.assertEqual(len(d["patch"]["docs/guia rapido.md"]), 1)


class TestHash(Base):
    def hashes(self) -> dict[str, str]:
        return {s["id"]: s["hash"] for s in carregar(self.pasta)["secoes"]}

    def test_muda_com_o_texto_da_secao_e_so_dela(self):
        antes = self.hashes()
        self.escrever(self.texto().replace("pede link compartilhável", "pede um link compartilhável"))
        depois = self.hashes()
        self.assertNotEqual(antes[S2], depois[S2])
        self.assertEqual({k: v for k, v in antes.items() if k != S2}, {k: v for k, v in depois.items() if k != S2})

    def test_muda_com_o_titulo(self):
        antes = self.hashes()["resumo"]
        self.escrever(self.texto().replace("## Resumo\n", "## Resumo #\n"))  # mesmo título e id, outra linha
        self.assertNotEqual(antes, self.hashes()["resumo"])

    def test_muda_com_a_evidencia(self):
        antes = self.hashes()
        with (self.pasta / "evidencias" / "b110-1440-claro.svg").open("a") as f:
            f.write("<!-- outra captura -->")
        depois = self.hashes()
        self.assertNotEqual(antes[S1], depois[S1])
        self.assertEqual(antes[S2], depois[S2])

    def test_secao_nova_no_fim_nao_muda_as_outras(self):
        antes = self.hashes()
        self.escrever(self.texto() + "\n\n## Nova\n\ntexto\n")
        depois = self.hashes()
        self.assertEqual(antes, {k: v for k, v in depois.items() if k != "nova"})

    def test_rodada_2_da_fixture(self):
        antes = self.hashes()
        shutil.copy(self.pasta / "rodada-2" / "review.md", self.pasta / "review.md")
        self.assertEqual(conferir(self.pasta), [])
        depois = self.hashes()
        nova = "9f8e7d6-rotulo-do-botao-de-informacao-em-portugues"
        self.assertEqual(list(depois), ["resumo", S1, S2, nova, "decisoes"])
        self.assertNotEqual(antes[S1], depois[S1])
        self.assertEqual([antes[k] for k in ("resumo", S2, "decisoes")], [depois[k] for k in ("resumo", S2, "decisoes")])


if __name__ == "__main__":
    unittest.main()
