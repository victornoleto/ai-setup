import http.client
import json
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

RAIZ = Path(__file__).resolve().parent.parent
CLI = RAIZ / "cli.py"
FIXTURE = RAIZ / "fixtures" / "sessao-exemplo"


def abrir(pasta, *extra):
    p = subprocess.Popen([sys.executable, str(CLI), str(pasta), "--no-open", *extra],
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    linha = p.stderr.readline()
    m = re.search(r"validator: http://127\.0\.0\.1:(\d+)/", linha)
    if not m:
        p.kill()
        raise AssertionError(f"sem URL no stderr: {linha!r}")
    return p, int(m.group(1))


def pedir(porta, metodo, caminho, corpo=None, token=None):
    c = http.client.HTTPConnection("127.0.0.1", porta, timeout=5)
    h = {"Host": f"127.0.0.1:{porta}"}
    if metodo != "GET":
        h.update({"Origin": f"http://127.0.0.1:{porta}", "X-Validator-Token": token or "",
                  "Content-Type": "application/json"})
    c.request(metodo, caminho, body=json.dumps(corpo).encode() if corpo is not None else None, headers=h)
    r = c.getresponse()
    body = r.read()
    c.close()
    return r.status, body


def token(porta):
    _, html = pedir(porta, "GET", "/")
    return re.search(rb'name="validator-token" content="([^"]+)"', html).group(1).decode()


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

    def iniciar(self, *extra):
        p, porta = abrir(self.pasta, *extra)
        self.procs.append(p)
        return p, porta

    def test_cli_check_ok_sai_0(self):
        r = subprocess.run([sys.executable, str(CLI), "check", str(self.pasta)], capture_output=True, text=True)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))

    def test_cli_pasta_invalida_sai_2(self):
        (self.pasta / "validator.json").write_text("{")
        for args in (["check", str(self.pasta)], [str(self.pasta), "--no-open"]):
            r = subprocess.run([sys.executable, str(CLI), *args], capture_output=True, text=True, timeout=10)
            self.assertEqual(r.returncode, 2, args)
            self.assertIn("validator.json: JSON inválido (linha 1, coluna 2)", r.stderr)
            self.assertNotIn("Traceback", r.stderr)

    def test_cli_enviar_imprime_e_sai_0(self):
        p, porta = self.iniciar()
        t = token(porta)
        self.assertEqual(pedir(porta, "PUT", "/api/respostas/b110-01", {"estado": "aprovado"}, t)[0], 200)
        inicio = time.monotonic()
        self.assertEqual(pedir(porta, "POST", "/api/enviar", {}, t)[0], 200)
        codigo = p.wait(timeout=5)
        self.assertLess(time.monotonic() - inicio, 2)
        self.assertEqual(codigo, 0)
        saida = p.stdout.read().strip().splitlines()
        self.assertEqual(len(saida), 1)
        doc = json.loads(saida[0])
        self.assertEqual(doc, json.loads((self.pasta / "respostas.json").read_text()))
        self.assertEqual(doc["respostas"]["b110-01"]["estado"], "aprovado")

    def test_cli_sigterm_sai_130_sem_stdout(self):
        p, porta = self.iniciar()
        pedir(porta, "PUT", "/api/respostas/b110-01", {"estado": "aprovado"}, token(porta))
        p.send_signal(signal.SIGTERM)
        self.assertEqual(p.wait(timeout=5), 130)
        self.assertEqual(p.stdout.read(), "")
        self.assertIn("b110-01", json.loads((self.pasta / "respostas.json").read_text())["respostas"])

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


if __name__ == "__main__":
    unittest.main()
