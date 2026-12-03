// A 390 px: o sumário e as anotações abrem por cima, a barra de anotar fica presa embaixo e nada rola de lado.
import type { Page } from "@playwright/test";
import { S1, S2, STATS, abrir, barra, bloco, cartoes, disco, resumo, secao, selecionar, semRolagemHorizontal, topo } from "./ajuda";
import { expect, test } from "./servidor";

test.use({ viewport: { width: 390, height: 844 } });

const galeria = (page: Page) => page.locator(".palco-galeria .fancybox__container");
const porCima = (page: Page, nome: string) => page.getByRole("dialog", { name: nome });
const faixa = (page: Page) => page.getByRole("group", { name: "Anotações" });

test("sem rolagem horizontal no documento, na galeria e no resumo", async ({ page, review }) => {
  await abrir(page, review.url);
  await semRolagemHorizontal(page);
  await expect(page.getByRole("complementary")).toHaveCount(0); // as colunas do lado não existem
  await secao(page, S2).getByRole("button", { name: /^Ampliar: Tabela/ }).first().click();
  await expect(galeria(page)).toBeVisible();
  await semRolagemHorizontal(page);
  await page.keyboard.press("Escape");
  await expect(galeria(page)).toHaveCount(0);
  await topo(page).getByRole("button", { name: /\(R\)$/ }).click();
  await expect(resumo(page)).toBeVisible();
  await semRolagemHorizontal(page);
});

test("Seção 1 de 4 abre o sumário por cima e escolher fecha", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.getByRole("button", { name: "Seção 1 de 4" }).click();
  const sum = porCima(page, "Sumário");
  await expect(sum).toBeVisible();
  await expect(sum.locator("[data-secao]")).toHaveCount(4);
  await sum.locator("[data-secao]").nth(2).click();
  await expect(sum).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Seção 3 de 4" })).toBeVisible();
  await expect(page.getByRole("heading", { level: 2, name: /Calculadora de LETF/ })).toBeInViewport();
});

test("comenta um trecho com a barra presa embaixo, e a faixa abre os cartões", async ({ page, review }) => {
  await abrir(page, review.url);
  await expect(faixa(page)).toContainText("Sem anotações");
  await selecionar(page, [bloco(S1, 0), "calculadora"]);
  await expect(barra(page)).toBeVisible();
  const b = (await barra(page).boundingBox())!;
  expect(b.x).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width).toBeLessThanOrEqual(390);
  await barra(page).getByRole("button", { name: /^Comentar/ }).click();
  await page.getByLabel("Comentário sobre o trecho").fill("Qual calculadora?");
  await page.getByRole("dialog", { name: "Nova anotação" }).getByRole("button", { name: /^Comentar/ }).click();
  await expect(faixa(page)).toContainText("1 anotação");
  await semRolagemHorizontal(page);
  await faixa(page).getByRole("button", { name: "Ver" }).click();
  const anot = porCima(page, "Anotações");
  await expect(anot).toBeVisible();
  await expect(cartoes(page)).toHaveCount(1);
  await expect(cartoes(page).first()).toContainText("Qual calculadora?");
  await expect(anot.getByLabel("Comentário geral")).toBeVisible();
  await anot.getByRole("button", { name: "Fechar" }).click();
  await expect(anot).toHaveCount(0);
  expect(disco(review.pasta).anotacoes[0]).toMatchObject({ tipo: "comentario", trecho: "calculadora" });
});

test("aprova pelo botão da seção", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S1).getByRole("button", { name: "Aprovar seção (A)" }).click();
  await expect(page.getByRole("button", { name: "Seção 2 de 4" })).toBeVisible();
  await expect(topo(page)).toContainText("1/4");
  expect(disco(review.pasta).secoes[S1].estado).toBe("aprovada");
});

test("o modal do arquivo ocupa a tela e deixa a faixa à vista", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S2).getByRole("button", { name: "stats-table.html:13" }).click();
  const modal = page.getByRole("dialog", { name: /^Arquivo/ });
  await expect(modal).toBeVisible();
  await expect(modal.locator('tr[data-alvo-linha="true"]')).toBeVisible();
  const f = (await faixa(page).boundingBox())!;
  // vai do topo até a faixa (a medida espera a animação de entrada assentar)
  await expect.poll(async () => { const m = (await modal.boundingBox())!; return [m.x, m.width, m.y + m.height]; }).toEqual([0, 390, f.y]);
  expect((await modal.boundingBox())!.height).toBeGreaterThan(600);
  await semRolagemHorizontal(page);
  // a linha anota, com a barra dentro da tela
  await modal.getByRole("button", { name: `Selecionar linha 14 de ${STATS}` }).click();
  const b = (await barra(page).boundingBox())!;
  expect(b.x).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width).toBeLessThanOrEqual(390);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
});

test("diff do documento e barra de anotação cabem em 390 px", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S2).getByRole("button", { name: `Selecionar linha 14 de ${STATS}` }).first().click();
  await expect(barra(page)).toBeVisible();
  const b = (await barra(page).boundingBox())!;
  expect(b.x).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width).toBeLessThanOrEqual(390);
  await semRolagemHorizontal(page);
});

test("a galeria deixa a faixa das anotações à vista", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S2).getByRole("button", { name: "Ampliar: Tabela de estatísticas, 1440, claro" }).click();
  await expect(galeria(page)).toBeVisible();
  await expect(faixa(page)).toBeVisible();
  await page.getByRole("button", { name: "Próxima evidência" }).click();
  await expect(galeria(page).locator(".f-counter")).toHaveText(/2\s*\/\s*\d/);
});
