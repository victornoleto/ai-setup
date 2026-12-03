// Fixture: copia fixtures/sessao-exemplo para um tmp, sobe `cli.py <copia> --no-open` e expõe a URL e a saída.
import { test as base } from "@playwright/test";
import { spawn, type ChildProcess } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const RAIZ = resolve(import.meta.dirname, "..", "..");

export type Saida = { codigo: number | null; stdout: string };
export type Review = {
  url: string;
  pasta: string;
  /** Espera o comando que está no ar sair (o Enviar o encerra). */
  saida(): Promise<Saida>;
  /** Sobe o comando de novo na mesma pasta, como o agente faz na rodada seguinte. */
  reabrir(): Promise<void>;
};

type Processo = { proc: ChildProcess; url: string; saida: Promise<Saida> };

async function subir(pasta: string): Promise<Processo> {
  const proc = spawn("python3", [join(RAIZ, "cli.py"), pasta, "--no-open"]);
  let stdout = "";
  proc.stdout!.on("data", (d) => (stdout += d));
  const saida = new Promise<Saida>((ok) => proc.on("exit", (codigo) => ok({ codigo, stdout })));
  const url = await new Promise<string>((ok, falha) => {
    let err = "";
    proc.stderr!.on("data", (d) => {
      err += d;
      const m = err.match(/review: (http:\/\/127\.0\.0\.1:\d+\/)/);
      if (m) ok(m[1]);
    });
    proc.on("exit", (c) => falha(new Error(`review saiu com ${c}: ${err}`)));
    setTimeout(() => falha(new Error(`review não subiu: ${err}`)), 5000);
  });
  return { proc, url, saida };
}

// `preparar`: mexe na cópia da fixture antes de o comando subir (test.use({ preparar: (pasta) => … })).
export const test = base.extend<{ review: Review; preparar: ((pasta: string) => void) | undefined }>({
  preparar: [undefined, { option: true }],
  review: async ({ preparar }, use) => {
    const tmp = mkdtempSync(join(tmpdir(), "review-e2e-"));
    const pasta = join(tmp, "s");
    cpSync(join(RAIZ, "fixtures", "sessao-exemplo"), pasta, { recursive: true });
    preparar?.(pasta);
    let atual = await subir(pasta);
    await use({
      url: atual.url,
      pasta,
      saida: () => atual.saida,
      async reabrir() {
        await atual.saida;
        atual = await subir(pasta);
      },
    });
    if (atual.proc.exitCode === null) atual.proc.kill("SIGTERM");
    await atual.saida;
    rmSync(tmp, { recursive: true, force: true });
  },
});

export { expect } from "@playwright/test";
