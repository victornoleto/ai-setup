#!/usr/bin/env python3
"""Testa o hook instrucao-da-pasta num projeto falso. Uso: python3 tests/test_instrucao_da_pasta.py"""
import json, os, subprocess, sys, tempfile, unittest

HOOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../adapters/claude/hooks/instrucao-da-pasta.py")


class InstrucaoDaPasta(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.raiz = self.arq("projeto/CLAUDE.md", "REGRA DA RAIZ") and os.path.join(self.tmp.name, "projeto")
        self.arq("projeto/api/CLAUDE.md", "<!-- nota de mantenedor -->\nREGRA DA API")
        self.arq("projeto/api/app/Foo.php", "<?php")
        self.arq("projeto/web/src/a.tsx", "x")

    def arq(self, caminho, texto):
        p = os.path.join(self.tmp.name, caminho)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as f:
            f.write(texto)
        return p

    def hook(self, entrada):
        env = {**os.environ, "HOME": f"{self.tmp.name}/home", "XDG_RUNTIME_DIR": f"{self.tmp.name}/run",
               "CLAUDE_PROJECT_DIR": self.raiz}
        env.pop("CLAUDE_CONFIG_DIR", None)
        r = subprocess.run([sys.executable, HOOK], input=entrada, capture_output=True, text=True, env=env, timeout=5)
        self.assertEqual((r.returncode, r.stderr), (0, ""))
        return json.loads(r.stdout)["hookSpecificOutput"]["additionalContext"] if r.stdout else ""

    def bash(self, comando, cwd=None, **extra):
        return self.hook(json.dumps({"hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": "s1",
                                     "cwd": cwd or self.raiz, "tool_input": {"command": comando}, **extra}))

    def carregou(self, caminho, motivo="nested_traversal"):
        return self.hook(json.dumps({"hook_event_name": "InstructionsLoaded", "session_id": "s1", "cwd": self.raiz,
                                     "file_path": os.path.join(self.raiz, caminho), "load_reason": motivo}))

    def test_entrega_a_instrucao_da_pasta_tocada(self):
        texto = self.bash("rg -n x api/app/Foo.php")
        self.assertIn("REGRA DA API", texto)
        self.assertIn(f"{self.raiz}/api/CLAUDE.md", texto)
        self.assertNotIn("nota de mantenedor", texto)
        self.assertNotIn("REGRA DA RAIZ", texto)

    def test_entrega_uma_vez_por_sessao(self):
        self.bash("rg -n x api/app/Foo.php")
        self.assertEqual(self.bash("rg x api/app/Foo.php"), "")

    def test_nao_repete_o_que_o_claude_code_ja_carregou(self):
        self.carregou("api/CLAUDE.md")
        self.assertEqual(self.bash("rg -n x api/app/Foo.php"), "")

    def test_leitura_simples_fica_com_o_claude_code(self):
        for leitura in ("cat api/app/Foo.php", "sed -n 1,20p api/app/Foo.php", "head -5 api/app/Foo.php",
                        "sed -n 1,9p api/app/Foo.php; sed -n 20,30p api/app/Foo.php",
                        "cat web/a.ts && sed -n 1,9p api/app/Foo.php\nhead -3 api/app/Foo.php"):
            self.assertEqual(self.bash(leitura), "", leitura)
        self.assertIn("REGRA DA API", self.bash("cat api/app/Foo.php | head"))

    def test_leitura_junto_de_outro_comando_e_do_hook(self):
        self.assertIn("REGRA DA API", self.bash("sed -n 1,9p api/app/Foo.php; git status"))

    def test_compactacao_entrega_de_novo(self):
        self.bash("rg -n x api/app/Foo.php")
        self.carregou("CLAUDE.md", "compact")
        self.assertIn("REGRA DA API", self.bash("rg -n x api/app/Foo.php"))

    def test_subagente_tem_a_propria_entrega(self):
        self.bash("rg -n x api/app/Foo.php")
        self.assertIn("REGRA DA API", self.bash("rg -n x api/app/Foo.php", agent_id="a1"))

    def test_segue_o_cd_do_comando(self):
        self.assertIn("REGRA DA API", self.bash("cd api && php artisan test"))
        self.assertIn("REGRA DA API", self.bash("cat app/Foo.php | head", cwd=f"{self.raiz}/api", session_id="s2"))

    def test_regra_com_paths_do_projeto_e_do_usuario(self):
        self.arq("projeto/.claude/rules/web.md", '---\npaths:\n  - "web/**"   # front\n---\nREGRA DO WEB')
        self.arq("home/.claude/rules/ui.md", '---\npaths: ["**/*.{css,tsx}"]\n---\nPISO DE UI')
        texto = self.bash("python3 - <<'X'\nopen('web/src/a.tsx','w')\nX")
        self.assertIn("REGRA DO WEB", texto)
        self.assertIn("PISO DE UI", texto)
        self.assertNotIn("paths", texto)
        self.assertNotIn("PISO DE UI", self.bash("rg -n x api/app/Foo.php", session_id="s3"))

    def test_regra_sem_paths_ja_entrou_na_abertura(self):
        self.arq("projeto/.claude/rules/geral.md", "REGRA GERAL")
        self.assertNotIn("REGRA GERAL", self.bash("rg -n x api/app/Foo.php"))

    def test_claude_md_vence_agents_md_na_mesma_pasta(self):
        self.arq("projeto/api/AGENTS.md", "COPIA VELHA")
        self.arq("projeto/web/AGENTS.md", "SO AGENTS")
        self.assertNotIn("COPIA VELHA", self.bash("rg -n x api/app/Foo.php"))
        self.assertIn("SO AGENTS", self.bash("rg -n x web/src/a.tsx"))

    def test_symlink_para_arquivo_ja_carregado_nao_repete(self):
        alvo = self.arq("projeto/.ai/angular.md", "GUIA")
        os.symlink(alvo, f"{self.raiz}/web/AGENTS.md")
        self.carregou(".ai/angular.md", "include")
        self.assertEqual(self.bash("rg -n x web/src/a.tsx"), "")

    def test_ignora_vendor_e_o_que_esta_fora_do_projeto(self):
        self.arq("projeto/api/vendor/x/CLAUDE.md", "DE TERCEIRO")
        self.arq("projeto/api/vendor/x/y.php", "")
        self.arq("outro/CLAUDE.md", "OUTRO PROJETO")
        self.arq("outro/z.php", "")
        self.assertEqual(self.bash("rg x ../outro/z.php"), "")
        self.assertNotIn("DE TERCEIRO", self.bash("rg x api/vendor/x/y.php"))

    def test_instrucao_grande_vira_ponteiro(self):
        self.arq("projeto/web/CLAUDE.md", "GRANDE " * 2000)
        texto = self.bash("rg -n x web/src/a.tsx")
        self.assertIn(f"{self.raiz}/web/CLAUDE.md", texto)
        self.assertLess(len(texto), 1000)

    def test_raiz_que_nao_existe_mais_nao_trava(self):
        self.raiz = os.path.join(self.tmp.name, "projeto-apagado")
        self.assertEqual(self.bash(f"cd {self.raiz} && ls", cwd=self.tmp.name), "")

    def test_entrada_quebrada_nao_atrapalha_o_comando(self):
        self.assertEqual(self.hook("isto não é json"), "")
        self.assertEqual(self.hook("{}"), "")


if __name__ == "__main__":
    unittest.main()
