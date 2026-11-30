import { readFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { expect, test } from "./servidor";

const disco = (pasta: string) => JSON.parse(readFileSync(join(pasta, "respostas.json"), "utf8"));
const linha = (page: Page, n: number) => page.getByRole("navigation", { name: "Itens" }).getByRole("button").nth(n - 1);
const cabecalho = (page: Page) => page.getByTestId("item-cabecalho");
const resposta = (page: Page) => page.getByRole("complementary", { name: "Sua resposta" });

async function abrir(page: Page, url: string) {
  await page.goto(url);
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
}

test("A aprova e avança", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("a");
  await expect(linha(page, 1)).toContainText("Aprovado");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  await expect(page.getByText(/Salvo às \d\d:\d\d/)).toBeVisible();
  expect(disco(validator.pasta).respostas["b110-01"].estado).toBe("aprovado");
});

test("M, texto e Ctrl+Enter pedem mudança", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("m");
  await expect(resposta(page).getByLabel("O que quero que mude")).toBeFocused();
  await page.keyboard.type("A coluna CAGR precisa de largura mínima");
  await page.keyboard.press("Control+Enter");
  await expect(linha(page, 1)).toContainText("Mudança");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  const sessao = resposta(page).getByRole("list", { name: "Nesta sessão" });
  await expect(sessao).toContainText("A coluna CAGR precisa de largura mínima");
  expect(disco(validator.pasta).respostas["b110-01"]).toMatchObject({ estado: "mudanca", texto: "A coluna CAGR precisa de largura mínima" });
});

test("Pedir mudança desabilitado sem texto", async ({ page, validator }) => {
  await abrir(page, validator.url);
  const botao = resposta(page).getByRole("button", { name: "Pedir mudança (Ctrl+Enter)" });
  await expect(botao).toBeDisabled();
  await resposta(page).getByLabel("O que quero que mude").fill("ajuste");
  await expect(botao).toBeEnabled();
});

test("P pula", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("p");
  await expect(linha(page, 1)).toContainText("Pulado");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  expect(disco(validator.pasta).respostas["b110-01"].estado).toBe("pulado");
});

test("J e K navegam", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("j");
  await page.keyboard.press("j");
  await expect(cabecalho(page)).toContainText("Item 3 de 9");
  await page.keyboard.press("k");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  await expect(linha(page, 2)).toHaveAttribute("aria-current", "true");
});

test("1 a 3 e A em decidir", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await linha(page, 8).click();
  await expect(cabecalho(page)).toContainText("Item 8 de 9 · Decidir");
  await page.keyboard.press("2");
  await expect(page.getByRole("radio", { name: /Backlens/ })).toHaveAttribute("aria-checked", "true");
  await expect(resposta(page).getByRole("button", { name: "Confirmar (A)" })).toBeVisible();
  await page.keyboard.press("a");
  await expect(linha(page, 8)).toContainText("Decidido");
  expect(disco(validator.pasta).respostas["d009"]).toMatchObject({ estado: "decidido", opcao: "b" });
});

test("A sem escolha aceita a recomendada", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await linha(page, 9).click();
  await expect(page.getByRole("radio").first()).toContainText("Sim, 10 para Pro e 20 para Pro+");
  await expect(page.getByRole("radio").first()).toContainText("Recomendada");
  await expect(resposta(page).getByRole("button", { name: "Aceitar a recomendada (A)" })).toBeVisible();
  await page.keyboard.press("a");
  expect(disco(validator.pasta).respostas["max-portfolios"]).toMatchObject({ estado: "decidido", opcao: "sim" });
});

test("tecla dentro do campo não dispara atalho", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await resposta(page).getByLabel("O que quero que mude").click();
  await page.keyboard.type("apj");
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
  await expect(linha(page, 1)).toContainText("Espera");
  await expect(page.getByText("Teclado pausado")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByText("Teclado ativo")).toBeVisible();
  await expect(resposta(page).getByLabel("O que quero que mude")).toHaveValue("apj");
});

test("recarregar mantém respostas", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("a");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  await page.keyboard.press("a");
  await expect(cabecalho(page)).toContainText("Item 3 de 9");
  await page.reload();
  await expect(cabecalho(page)).toContainText("Item 3 de 9");
  await expect(linha(page, 1)).toContainText("Aprovado");
  await expect(linha(page, 2)).toContainText("Aprovado");
  await expect(page.getByText("2 de 9 respondidos")).toBeVisible();
});

test("clicar em Nesta sessão leva ao item", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("a");
  await resposta(page).getByRole("list", { name: "Nesta sessão" }).getByRole("button").first().click();
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
});

test("navegar não perde o rascunho do campo", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await resposta(page).getByLabel("O que quero que mude").fill("rascunho");
  await page.keyboard.press("Escape");
  await page.keyboard.press("j");
  await page.keyboard.press("k");
  await expect(resposta(page).getByLabel("O que quero que mude")).toHaveValue("rascunho");
});

test.describe("evidência ausente", () => {
  test("mostra Arquivo não encontrado", async ({ page, validator }) => {
    await abrir(page, validator.url);
    unlinkSync(join(validator.pasta, "evidencias", "b110-390-escuro.svg"));
    await page.reload();
    await expect(page.getByText("Arquivo não encontrado")).toBeVisible();
    await expect(page.getByRole("img", { name: "1440, claro" })).toBeVisible();
  });
});
