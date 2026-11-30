import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { expect, test } from "./servidor";

const cabecalho = (page: Page) => page.getByTestId("item-cabecalho");
const linha = (page: Page, n: number) => page.getByRole("navigation", { name: "Itens" }).getByRole("button").nth(n - 1);

async function abrir(page: Page, url: string) {
  await page.goto(url);
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
}

const galeria = (page: Page) => page.locator(".palco-galeria .fancybox__container");
const contador = (page: Page) => galeria(page).locator(".f-counter");

test("E abre a galeria, → troca, Esc fecha", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("e");
  await expect(galeria(page)).toBeVisible();
  await expect(contador(page)).toHaveText(/1\s*\/\s*2/);
  await page.keyboard.press("ArrowRight");
  await expect(contador(page)).toHaveText(/2\s*\/\s*2/);
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
  await page.keyboard.press("Escape");
  await expect(galeria(page)).toHaveCount(0);
});

test("com a galeria aberta o painel de resposta segue visível e editável", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.getByRole("button", { name: "Ampliar evidência: 390, escuro" }).click();
  await expect(contador(page)).toHaveText(/2\s*\/\s*2/);
  const painel = page.getByRole("complementary", { name: "Sua resposta" });
  await expect(painel).toBeVisible();
  await page.keyboard.press("m");
  await page.keyboard.type("jk ← nada disso navega");
  await expect(contador(page)).toHaveText(/2\s*\/\s*2/);
  await page.keyboard.press("Escape");
  await expect(galeria(page)).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(contador(page)).toHaveText(/1\s*\/\s*2/);
  await page.keyboard.press("m");
  await page.keyboard.press("Control+Enter");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  await expect(galeria(page)).toHaveCount(0);
  await expect(linha(page, 1)).toContainText("Mudança");
});

test("clicar na própria imagem abre a galeria", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.getByRole("img", { name: "390, escuro" }).click();
  await expect(contador(page)).toHaveText(/2\s*\/\s*2/);
});

test("A com a galeria aberta aprova e a fecha", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("e");
  await expect(galeria(page)).toBeVisible();
  await page.keyboard.press("a");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  await expect(galeria(page)).toHaveCount(0);
  await expect(linha(page, 1)).toContainText("Aprovado");
});

test("antes e depois alterna Lado a lado e Deslizante na galeria", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("j");
  await page.keyboard.press("e");
  const g = galeria(page);
  await expect(g.getByRole("img", { name: "cabeçalho — antes" })).toBeVisible();
  await g.getByRole("radio", { name: "Deslizante" }).click();
  await expect(g.getByRole("slider", { name: "Deslizar entre antes e depois" })).toBeVisible();
  await g.getByRole("radio", { name: "Lado a lado" }).click();
  await expect(g.getByRole("slider")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(g).toHaveCount(0);
});

test("log abre inteiro na galeria", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await linha(page, 3).click();
  await page.keyboard.press("e");
  await expect(galeria(page)).toContainText("ENGINE 301 passed");
});

test("R abre resumo com contagens e avisa itens que esperam", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("a");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  await page.keyboard.press("m");
  await page.keyboard.type("mais contraste no cabeçalho");
  await page.keyboard.press("Control+Enter");
  await expect(cabecalho(page)).toContainText("Item 3 de 9");
  await page.keyboard.press("p");
  await expect(cabecalho(page)).toContainText("Item 4 de 9");
  await page.keyboard.press("r");
  const resumo = page.getByRole("region", { name: "Resumo da sessão" });
  await expect(resumo).toBeVisible();
  await expect(resumo.getByTestId("conta-aprovado")).toHaveText(/1\s*aprovados/);
  await expect(resumo.getByTestId("conta-mudanca")).toHaveText(/1\s*com mudança/);
  await expect(resumo.getByTestId("conta-pulado")).toHaveText(/1\s*pulados/);
  await expect(resumo.getByTestId("conta-faltando")).toHaveText(/6\s*faltando/);
  await expect(resumo).toContainText("mais contraste no cabeçalho");
  await expect(resumo).toContainText("7 itens ainda esperam você");
});

test("Esc volta do resumo", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("r");
  await expect(page.getByRole("region", { name: "Resumo da sessão" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
});

test("Ctrl+Enter no resumo envia e o processo sai com o JSON", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("a");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  await linha(page, 8).click();
  await page.keyboard.press("3");
  await page.keyboard.press("a");
  await expect(linha(page, 8)).toContainText("Decidido");
  await page.keyboard.press("r");
  await page.keyboard.press("Control+Enter");
  await expect(page.getByText("Respostas enviadas")).toBeVisible();
  await expect(page.getByText("Pode fechar esta aba.")).toBeVisible();
  const { codigo, stdout } = await validator.saida();
  expect(codigo).toBe(0);
  const doc = JSON.parse(stdout);
  expect(doc.respostas["b110-01"].estado).toBe("aprovado");
  expect(doc.respostas["d009"]).toMatchObject({ estado: "decidido", opcao: "c" });
  expect(doc.enviado_em).not.toBeNull();
  expect(doc).toEqual(JSON.parse(readFileSync(join(validator.pasta, "respostas.json"), "utf8")));
});

test("último pendente respondido abre o resumo", async ({ page, validator }) => {
  await abrir(page, validator.url);
  for (let i = 1; i <= 7; i++) {
    await expect(cabecalho(page)).toContainText(`Item ${i} de 9`);
    await page.keyboard.press("a");
  }
  await expect(cabecalho(page)).toContainText("Item 8 de 9");
  await page.keyboard.press("a");
  await expect(cabecalho(page)).toContainText("Item 9 de 9");
  await page.keyboard.press("a");
  await expect(page.getByRole("region", { name: "Resumo da sessão" })).toBeVisible();
  await expect(page.getByText("ainda esperam você")).toHaveCount(0);
});

test("tema escuro troca data-theme", async ({ page, validator }) => {
  await abrir(page, validator.url);
  const antes = await page.evaluate(() => document.documentElement.dataset.theme);
  await page.getByRole("button", { name: /Mudar para tema/ }).click();
  const depois = await page.evaluate(() => document.documentElement.dataset.theme);
  expect(depois).not.toBe(antes);
  expect(["light", "dark"]).toContain(depois);
});
