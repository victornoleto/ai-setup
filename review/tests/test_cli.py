import http.client
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from urllib.parse import quote

RAIZ = Path(__file__).resolve().parent.parent
CLI = RAIZ / "cli.py"
FIXTURE = RAIZ / "fixtures" / "sessao-exemplo"
TEXTO = {"tipo": "comentario", "secao": "resumo", "bloco": 0, "trecho": "Vol", "ancora": {"de": 60, "ate": 63},
         "texto": "Por quê?"}


def abrir(pasta, *extra, env=None):
    p = subprocess.Popen([sys.executable, str(CLI), str(pasta), *extra],
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env)
    linha = p.stderr.readline()
    m = re.search(r"review: http://127\.0\.0\.1:(\d+)/", linha)
    if not m:
        p.kill()
        raise AssertionError(f"sem URL no stderr: {linha!r}{p.stderr.read()}")
    return p, int(m.group(1))


def pedir(porta, metodo, caminho, corpo=None, token=None):
    c = http.client.HTTPConnection("127.0.0.1", porta, timeout=5)
    h = {"Host": f"127.0.0.1:{porta}"}
    if metodo != "GET":
        h.update({"Origin": f"http://127.0.0.1:{porta}", "X-Review-Token": token or "",
                  "Content-Type": "application/json"})
    c.request(metodo, caminho, body=json.dumps(corpo).encode() if corpo is not None else None, headers=h)
    r = c.getresponse()
    body = r.read()
    c.close()
    return r.status, body


def token(porta):
    _, html = pedir(porta, "GET", "/")
    return re.search(rb'name="review-token" content="([^"]+)"', html).group(1).decode()


class TestCli(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.pasta = Path(self._tmp.name) / "s"
        shutil.copytree(FIXTURE, self.pasta)
        self.procs = []

    def tearDown(self):
        for p in self.procs:
            if p.poll() is None:
                p.kill()
            p.wait()
            p.stdout.close()
            p.stderr.close()
        self._tmp.cleanup()

    def iniciar(self, *extra, abre=False, env=None):
        p, porta = abrir(self.pasta, *(() if abre else ("--no-open",)), *extra, env=env)
        self.procs.append(p)
        return p, porta

    def enviar(self, p, porta) -> dict:
        self.assertEqual(pedir(porta, "POST", "/api/enviar", {}, token(porta))[0], 200)
        self.assertEqual(p.wait(timeout=5), 0)
        return json.loads(p.stdout.read())

    def check(self):
        return subprocess.run([sys.executable, str(CLI), "check", str(self.pasta)], capture_output=True, text=True,
                              timeout=10)

    def navegador_falso(self) -> tuple[dict, Path]:
        """Um `xdg-open` no começo do PATH que só grava a URL num arquivo."""
        bin_ = Path(self._tmp.name) / "bin"
        bin_.mkdir()
        marca = Path(self._tmp.name) / "abriu.txt"
        (bin_ / "xdg-open").write_text(f'#!/bin/sh\nprintf "%s" "$1" > "{marca}"\n')
        (bin_ / "xdg-open").chmod(0o755)
        return {**os.environ, "PATH": f"{bin_}{os.pathsep}{os.environ['PATH']}"}, marca

    def test_cli_check_ok_sai_0(self):
        r = self.check()
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))

    def test_cli_pasta_invalida_sai_2(self):
        (self.pasta / "review.md").write_text("texto sem título nem seção\n")
        for args in (["check", str(self.pasta)], [str(self.pasta), "--no-open"]):
            r = subprocess.run([sys.executable, str(CLI), *args], capture_output=True, text=True, timeout=10)
            self.assertEqual(r.returncode, 2, args)
            self.assertIn("review.md: falta o título", r.stderr)
            self.assertIn("review.md: precisa de ao menos uma seção", r.stderr)
            self.assertNotIn("Traceback", r.stderr)
            self.assertEqual(r.stdout, "")

    def test_check_acusa_replicas(self):
        (self.pasta / "replicas.json").write_text('{"rodada": 0, "replicas": {}}')
        r = self.check()
        self.assertEqual((r.returncode, r.stdout), (2, ""))
        self.assertEqual(r.stderr, "replicas.json: não há rodada anterior para responder\n")

    def test_replicas_invalidas_nao_abrem(self):
        (self.pasta / "replicas.json").write_text("{")
        r = subprocess.run([sys.executable, str(CLI), str(self.pasta), "--no-open"], capture_output=True, text=True,
                           timeout=10)
        self.assertEqual(r.returncode, 2)
        self.assertNotIn("Traceback", r.stderr)

    def test_cli_enviar_imprime_e_sai_0(self):
        p, porta = self.iniciar()
        t = token(porta)
        self.assertEqual(pedir(porta, "PUT", "/api/secoes/resumo", {}, t)[0], 200)
        self.assertEqual(pedir(porta, "PUT", "/api/anotacoes/a1", TEXTO, t)[0], 200)
        inicio = time.monotonic()
        status, corpo = pedir(porta, "POST", "/api/enviar", {}, t)
        self.assertEqual((status, json.loads(corpo)), (200, {"ok": True, "veredito": "mudancas"}))
        codigo = p.wait(timeout=5)
        self.assertLess(time.monotonic() - inicio, 2)
        self.assertEqual(codigo, 0)
        saida = p.stdout.read().strip().splitlines()
        self.assertEqual(len(saida), 1)
        doc = json.loads(saida[0])
        self.assertEqual(doc, json.loads((self.pasta / "respostas.json").read_text()))
        self.assertEqual((doc["versao"], doc["rodada"], doc["veredito"]), (3, 1, "mudancas"))
        self.assertEqual(doc["secoes"]["resumo"]["estado"], "aprovada")
        self.assertEqual(doc["anotacoes"][0]["conversa"][0]["texto"], "Por quê?")

    def test_cli_sigterm_sai_130_sem_stdout(self):
        p, porta = self.iniciar()
        pedir(porta, "PUT", "/api/secoes/resumo", {}, token(porta))
        p.send_signal(signal.SIGTERM)
        self.assertEqual(p.wait(timeout=5), 130)
        self.assertEqual(p.stdout.read(), "")
        self.assertIn("resumo", json.loads((self.pasta / "respostas.json").read_text())["secoes"])

    def test_cli_porta_ocupada_sai_1(self):
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        s.listen()
        porta = s.getsockname()[1]
        try:
            r = subprocess.run([sys.executable, str(CLI), str(self.pasta), "--no-open", "--port", str(porta)],
                               capture_output=True, text=True, timeout=10)
        finally:
            s.close()
        self.assertEqual(r.returncode, 1)
        self.assertIn(f"porta {porta} ocupada", r.stderr)

    def test_duas_instancias_portas_distintas(self):
        _, p1 = self.iniciar()
        _, p2 = self.iniciar()
        self.assertNotEqual(p1, p2)
        self.assertEqual(pedir(p1, "GET", "/api/sessao")[0], 200)
        self.assertEqual(pedir(p2, "GET", "/api/sessao")[0], 200)

    def test_reusa_a_porta(self):
        p, porta = self.iniciar()
        self.assertEqual((self.pasta / ".porta").read_text().strip(), str(porta))
        self.assertEqual(self.enviar(p, porta)["rodada"], 1)
        p2, porta2 = self.iniciar()  # sem --port: volta na mesma, para a página que ficou esperando achar
        self.assertEqual(porta2, porta)
        self.assertEqual(json.loads(pedir(porta2, "GET", "/api/pulso")[1]), {"rodada": 2, "pasta": str(self.pasta)})

    def test_porta_ocupada_cai_em_outra(self):
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        s.listen()
        ocupada = s.getsockname()[1]
        try:
            for conteudo in (str(ocupada), "não é porta", "80"):
                (self.pasta / ".porta").write_text(conteudo)
                p, porta = self.iniciar()
                self.assertNotIn(porta, (ocupada, 80), conteudo)
                self.assertEqual((self.pasta / ".porta").read_text().strip(), str(porta))
                self.enviar(p, porta)
        finally:
            s.close()

    def test_nao_abre_navegador_com_pagina_esperando(self):
        env, marca = self.navegador_falso()
        p, porta = self.iniciar(abre=True, env=env)
        self.assertEqual(pedir(porta, "GET", "/api/pulso?pasta=" + quote(str(self.pasta), safe=""))[0], 200)
        self.enviar(p, porta)
        self.assertFalse(marca.exists())

    def test_abre_navegador_sem_pagina_esperando(self):
        env, marca = self.navegador_falso()
        p, porta = self.iniciar(abre=True, env=env)
        fim = time.monotonic() + 6
        while not marca.exists() and time.monotonic() < fim:
            time.sleep(0.1)
        self.assertEqual(marca.read_text(), f"http://127.0.0.1:{porta}/")

    def test_no_open_nao_espera_o_pulso(self):
        env, marca = self.navegador_falso()
        inicio = time.monotonic()
        p, porta = self.iniciar(env=env)
        self.enviar(p, porta)
        self.assertLess(time.monotonic() - inicio, 2)
        self.assertFalse(marca.exists())

    def test_sigterm_durante_a_espera_do_pulso(self):
        env, marca = self.navegador_falso()
        p, _ = self.iniciar(abre=True, env=env)
        inicio = time.monotonic()
        p.send_signal(signal.SIGTERM)
        self.assertEqual(p.wait(timeout=5), 130)
        self.assertLess(time.monotonic() - inicio, 2)
        self.assertFalse(marca.exists())


if __name__ == "__main__":
    unittest.main()
