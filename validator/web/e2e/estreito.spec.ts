import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { expect, test } from "./servidor";

test.use({ viewport: { width: 390, height: 844 } });

const disco = (pasta: string) => JSON.parse(readFileSync(join(pasta, "respostas.json"), "utf8"));
const cabecalho = (page: Page) => page.getByTestId("item-cabecalho");
const faixa = (page: Page) => page.getByRole("complementary", { name: "Sua resposta" });

async function semRolagemHorizontal(page: Page) {
  const r = await page.evaluate(() => ({ s: document.documentElement.scrollWidth, c: document.documentElement.clientWidth }));
  expect(r.s).toBeLessThanOrEqual(r.c);
}

async function abrir(page: Page, url: string) {
  await page.goto(url);
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
}

test("sem rolagem horizontal em itens, resumo e galeria", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await semRolagemHorizontal(page);
  await page.getByRole("button", { name: /Ampliar evidência/ }).first().click();
  await expect(page.locator(".palco-galeria .fancybox__container")).toBeVisible();
  await semRolagemHorizontal(page);
  await page.keyboard.press("Escape");
  await expect(page.locator(".palco-galeria .fancybox__container")).toHaveCount(0);
  await page.getByRole("button", { name: /^Enviar/ }).click();
  await expect(page.getByRole("region", { name: "Resumo da sessão" })).toBeVisible();
  await semRolagemHorizontal(page);
});

test("botão Item N de M abre a lista por cima e escolher fecha", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await expect(page.getByRole("navigation", { name: "Itens" })).toHaveCount(0);
  await page.getByRole("button", { name: "Item 1 de 9" }).click();
  const nav = page.getByRole("navigation", { name: "Itens" });
  await expect(nav).toBeVisible();
  await nav.getByRole("button", { name: /^4\./ }).click();
  await expect(nav).toHaveCount(0);
  await expect(cabecalho(page)).toContainText("Item 4 de 9");
});

test("faixa embaixo aprova", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await faixa(page).getByRole("button", { name: "Aprovar (A)" }).click();
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  expect(disco(validator.pasta).respostas["b110-01"].estado).toBe("aprovado");
});

test("faixa embaixo pede mudança", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await faixa(page).getByLabel("O que quero que mude").fill("ajustar o espaçamento");
  await faixa(page).getByRole("button", { name: "Pedir mudança (Ctrl+Enter)" }).click();
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  expect(disco(validator.pasta).respostas["b110-01"]).toMatchObject({ estado: "mudanca", texto: "ajustar o espaçamento" });
});

test("decidir mostra Aceitar a recomendada e o comentário abaixo das opções", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.getByRole("button", { name: "Item 1 de 9" }).click();
  await page.getByRole("navigation", { name: "Itens" }).getByRole("button", { name: /^8\./ }).click();
  await expect(faixa(page).getByRole("button", { name: "Aceitar a recomendada (A)" })).toBeVisible();
  const comentario = page.getByLabel("Comentário ou outra resposta");
  await expect(comentario).toBeVisible();
  const yOpcoes = (await page.getByRole("radiogroup", { name: "Opções" }).boundingBox())!.y;
  const yComent = (await comentario.boundingBox())!.y;
  expect(yComent).toBeGreaterThan(yOpcoes);
  await comentario.fill("Outro nome: Quantbox");
  await expect(faixa(page).getByRole("button", { name: "Confirmar (A)" })).toBeVisible();
  await faixa(page).getByRole("button", { name: "Confirmar (A)" }).click();
  expect(disco(validator.pasta).respostas["d009"]).toMatchObject({ estado: "decidido", texto: "Outro nome: Quantbox", opcao: null });
});

test("galeria funciona e deixa a faixa de resposta à vista", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.getByRole("button", { name: /Ampliar evidência: 1440/ }).click();
  const contador = page.locator(".palco-galeria .f-counter");
  await expect(contador).toHaveText(/1\s*\/\s*2/);
  await page.getByRole("button", { name: "Próxima evidência" }).click();
  await expect(contador).toHaveText(/2\s*\/\s*2/);
  await expect(faixa(page)).toBeVisible();
  await expect(faixa(page).getByRole("button", { name: /Aprovar/ })).toBeVisible();
});

test("diff e barra de anotação cabem em 390 px", async ({ page, validator }) => {
  await abrir(page, validator.url);
  for (let i = 0; i < 3; i++) await page.keyboard.press("j");
  await expect(cabecalho(page)).toContainText("Item 4 de 9");
  await semRolagemHorizontal(page);
  await page.getByRole("button", { name: /Selecionar linha 14 de/ }).first().click();
  const barra = page.getByRole("toolbar", { name: "Anotar a seleção" });
  await expect(barra).toBeVisible();
  const b = (await barra.boundingBox())!;
  expect(b.x).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width).toBeLessThanOrEqual(390);
  await semRolagemHorizontal(page);
});
