// O que os e2e têm em comum: os ids da fixture, os localizadores das três colunas e a seleção de texto.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { expect } from "./servidor";

export const S1 = "resumo";
export const S2 = "a1b2c3d-cabecalho-da-tabela-de-estatisticas";
export const S3 = "d4e5f6a-calculadora-de-letf-guarda-o-estado-na-url";
export const S4 = "decisoes";
export const STATS = "web/src/app/backtest/results/stats-table.html";

export const disco = (pasta: string) => JSON.parse(readFileSync(join(pasta, "respostas.json"), "utf8"));
export const sumario = (page: Page) => page.getByRole("navigation", { name: "Sumário" });
export const linha = (page: Page, n: number) => sumario(page).locator("[data-secao]").nth(n - 1);
export const painel = (page: Page) => page.getByRole("complementary", { name: "Anotações" });
export const cartoes = (page: Page) => page.locator("[data-anotacao]");
export const secao = (page: Page, id: string) => page.locator(`[data-secao-doc="${id}"]`);
export const bloco = (id: string, n: number) => `[data-alvo="${id}/${n}"]`;
export const barra = (page: Page) => page.getByRole("toolbar", { name: "Anotar a seleção" });
export const topo = (page: Page) => page.getByRole("banner");

export async function abrir(page: Page, url: string) {
  await page.goto(url);
  await expect(page.getByRole("heading", { level: 1 })).toContainText("Tabela de estatísticas legível");
}

export type Ponto = [seletor: string, trecho: string];

// Seleciona do começo de `de` ao fim de `ate` (ou só `de`) e solta o ponteiro, como o mouse faria.
export async function selecionar(page: Page, de: Ponto, ate: Ponto = de) {
  await page.evaluate(
    ([a, b]) => {
      const achar = ([sel, t]: string[]) => {
        const w = document.createTreeWalker(document.querySelector(sel)!, NodeFilter.SHOW_TEXT);
        for (let n = w.nextNode(); n; n = w.nextNode()) {
          const i = n.textContent!.indexOf(t);
          if (i >= 0) return { n, i, f: i + t.length };
        }
        throw new Error(`trecho não achado: ${t}`);
      };
      const [ini, fim] = [achar(a), achar(b)];
      const r = document.createRange();
      r.setStart(ini.n, ini.i);
      r.setEnd(fim.n, fim.f);
      getSelection()!.removeAllRanges();
      getSelection()!.addRange(r);
      document.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }));
    },
    [de, ate],
  );
}

export async function centroDe(page: Page, [seletor, trecho]: Ponto) {
  return page.evaluate(
    ([sel, t]) => {
      const w = document.createTreeWalker(document.querySelector(sel)!, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) {
        const i = n.textContent!.indexOf(t);
        if (i < 0) continue;
        const r = document.createRange();
        r.setStart(n, i);
        r.setEnd(n, i + t.length);
        const b = r.getBoundingClientRect();
        return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
      }
      throw new Error(`trecho não achado: ${t}`);
    },
    [seletor, trecho],
  );
}

/** Comenta o trecho com C, o texto e Ctrl+Enter. */
export async function comentar(page: Page, ponto: Ponto, texto: string) {
  await selecionar(page, ponto);
  await expect(barra(page)).toBeVisible();
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre o trecho").fill(texto);
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page).filter({ hasText: texto })).toHaveCount(1);
}

export const resumo = (page: Page) => page.getByRole("region", { name: "Resumo da revisão" });
export const conta = (page: Page, nome: string) => resumo(page).locator(`[data-conta="${nome}"]`);
export const decisao = (page: Page, id: string) => secao(page, S4).locator(`[data-decisao="${id}"]`);
export const NOME = "nome-do-produto";
export const LIMITE = "subir-o-limite-de-portfolios-por-backtest-de-5-para-10";

/** Responde às duas decisões da fixture. */
export async function decidirTudo(page: Page) {
  await decisao(page, NOME).getByRole("radio", { name: /Quantfolio/ }).click();
  await expect(decisao(page, NOME)).toContainText("Decidido");
  await decisao(page, LIMITE).getByRole("radio", { name: /Não, manter 5/ }).click();
  await expect(decisao(page, LIMITE)).toContainText("Decidido");
}

export async function semRolagemHorizontal(page: Page) {
  const r = await page.evaluate(() => ({ s: document.documentElement.scrollWidth, c: document.documentElement.clientWidth }));
  expect(r.s).toBeLessThanOrEqual(r.c);
}
