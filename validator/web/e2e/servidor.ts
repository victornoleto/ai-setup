// Fixture: copia fixtures/sessao-exemplo para um tmp, sobe `cli.py <copia> --no-open` e expõe a URL e a saída.
import { test as base } from "@playwright/test";
import { spawn, type ChildProcess } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const RAIZ = resolve(import.meta.dirname, "..", "..");

export type Validator = {
  url: string;
  pasta: string;
  saida(): Promise<{ codigo: number | null; stdout: string }>;
};

export const test = base.extend<{ validator: Validator }>({
  // eslint-disable-next-line no-empty-pattern
  validator: async ({}, use) => {
    const tmp = mkdtempSync(join(tmpdir(), "validator-e2e-"));
    const pasta = join(tmp, "s");
    cpSync(join(RAIZ, "fixtures", "sessao-exemplo"), pasta, { recursive: true });
    const proc: ChildProcess = spawn("python3", [join(RAIZ, "cli.py"), pasta, "--no-open"]);
    let stdout = "";
    proc.stdout!.on("data", (d) => (stdout += d));
    const fim = new Promise<number | null>((ok) => proc.on("exit", (c) => ok(c)));
    const url = await new Promise<string>((ok, falha) => {
      let err = "";
      proc.stderr!.on("data", (d) => {
        err += d;
        const m = err.match(/validator: (http:\/\/127\.0\.0\.1:\d+\/)/);
        if (m) ok(m[1]);
      });
      setTimeout(() => falha(new Error(`validator não subiu: ${err}`)), 5000);
    });
    await use({ url, pasta, saida: async () => ({ codigo: await fim, stdout }) });
    if (proc.exitCode === null) proc.kill("SIGTERM");
    await fim;
    rmSync(tmp, { recursive: true, force: true });
  },
});

export { expect } from "@playwright/test";
