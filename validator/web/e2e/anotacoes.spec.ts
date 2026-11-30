import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { expect, test } from "./servidor";

const disco = (pasta: string) => JSON.parse(readFileSync(join(pasta, "respostas.json"), "utf8"));
const cabecalho = (page: Page) => page.getByTestId("item-cabecalho");
const resposta = (page: Page) => page.getByRole("complementary", { name: "Sua resposta" });
const linha = (page: Page, n: number) => page.getByRole("navigation", { name: "Itens" }).getByRole("button").nth(n - 1);

async function abrir(page: Page, url: string) {
  await page.goto(url);
  await expect(cabecalho(page)).toContainText("Item 1 de 9");
}

// Seleciona `trecho` dentro do primeiro elemento que casa com `seletor` e solta o ponteiro (como o mouse faria).
async function selecionar(page: Page, seletor: string, trecho: string) {
  await page.evaluate(
    ([sel, t]) => {
      const raiz = document.querySelector(sel)!;
      const w = document.createTreeWalker(raiz, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) {
        const i = n.textContent!.indexOf(t);
        if (i >= 0) {
          const r = document.createRange();
          r.setStart(n, i);
          r.setEnd(n, i + t.length);
          getSelection()!.removeAllRanges();
          getSelection()!.addRange(r);
          document.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }));
          return;
        }
      }
      throw new Error(`trecho não achado: ${t}`);
    },
    [seletor, trecho],
  );
  await expect(page.getByRole("toolbar", { name: "Anotar a seleção" })).toBeVisible();
}

test("trecho do contexto: C, texto e Ctrl+Enter gravam a anotação e o item vira mudança", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await selecionar(page, ".contexto", "leitura continua fácil");
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre o trecho").fill("Diga em quantos segundos");
  await page.keyboard.press("Control+Enter");
  await expect(resposta(page).locator("[data-anotacao]")).toHaveCount(1);
  await expect(cabecalho(page)).toContainText("Item 1 de 9"); // anotar não navega
  const r = disco(validator.pasta).respostas["b110-01"];
  expect(r.estado).toBe("mudanca");
  expect(r.anotacoes[0]).toMatchObject({ alvo: "contexto", tipo: "comentario", trecho: "leitura continua fácil", texto: "Diga em quantos segundos" });
  expect(r.anotacoes[0].ancora.ate - r.anotacoes[0].ancora.de).toBe("leitura continua fácil".length);
});

test("D risca na hora; rótulo rápido comenta com o rótulo; Esc descarta a seleção", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await selecionar(page, ".contexto", "botão");
  await page.keyboard.press("d");
  await selecionar(page, ".agente", "Sem rolagem horizontal");
  await page.getByRole("button", { name: "Por quê?" }).click();
  await selecionar(page, ".contexto", "métrica");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("toolbar", { name: "Anotar a seleção" })).toHaveCount(0);
  const ans = disco(validator.pasta).respostas["b110-01"].anotacoes;
  expect(ans.map((a: { tipo: string; alvo: string; texto?: string }) => [a.tipo, a.alvo, a.texto ?? null])).toEqual([
    ["riscar", "contexto", null],
    ["comentario", "agente", "Por quê?"],
  ]);
});

test("linhas do diff: clique e Shift+clique comentam o intervalo", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await linha(page, 4).click();
  await expect(cabecalho(page)).toContainText("Item 4 de 9");
  await page.getByRole("button", { name: "Selecionar linha 13 de web/src/app/backtest/results/stats-table.html" }).first().click();
  await page.getByRole("button", { name: "Selecionar linha 14 de web/src/app/backtest/results/stats-table.html" }).first().click({ modifiers: ["Shift"] });
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre o trecho").fill("Falta o aria-describedby");
  await page.getByRole("button", { name: /^Comentar Ctrl\+Enter$/ }).click();
  const an = disco(validator.pasta).respostas["b107-01"].anotacoes[0];
  expect(an).toMatchObject({ alvo: "evidencia:0", linhas: { arquivo: "web/src/app/backtest/results/stats-table.html", lado: "novo", de: 13, ate: 14 } });
  expect(an.trecho).toContain("+  <th>Volatility</th>");
  await expect(page.locator("tr.anotada")).toHaveCount(2); // +13 e +14; a linha removida não tem número novo
});

test("região na imagem: G, arrastar e comentar", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("e");
  const img = page.locator(".palco-galeria .fancybox__slide.is-selected img.f-panzoom__content:not(.is-clone)");
  await expect(img).toBeVisible();
  await page.waitForTimeout(400); // fim da animação de entrada
  await page.keyboard.press("g");
  const b = (await img.boundingBox())!;
  await page.mouse.move(b.x + b.width * 0.2, b.y + b.height * 0.2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width * 0.5, b.y + b.height * 0.6, { steps: 5 });
  await page.mouse.up();
  await page.getByLabel("Comentário sobre o trecho").fill("Corta o rodapé");
  await page.keyboard.press("Control+Enter");
  const an = disco(validator.pasta).respostas["b110-01"].anotacoes[0];
  expect(an.alvo).toBe("evidencia:0");
  expect(an.regiao.x).toBeCloseTo(0.2, 1);
  expect(an.regiao.w).toBeCloseTo(0.3, 1);
  expect(an.regiao.h).toBeCloseTo(0.4, 1);
  await expect(page.locator("[data-regiao-camada] .reg")).toHaveCount(1);
});

test("aprovar com anotação mantém a anotação; remover a última de uma mudança apaga a resposta", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await selecionar(page, ".contexto", "botão");
  await page.keyboard.press("d");
  await expect(resposta(page).locator("[data-anotacao]")).toHaveCount(1);
  await resposta(page).getByRole("button", { name: "Remover anotação 1" }).click();
  await expect(resposta(page).locator("[data-anotacao]")).toHaveCount(0);
  expect(disco(validator.pasta).respostas["b110-01"]).toBeUndefined();

  await selecionar(page, ".contexto", "botão");
  await page.keyboard.press("d");
  await page.locator("body").click({ position: { x: 5, y: 300 } });
  await page.keyboard.press("a");
  await expect(cabecalho(page)).toContainText("Item 2 de 9");
  const r = disco(validator.pasta).respostas["b110-01"];
  expect(r.estado).toBe("aprovado");
  expect(r.anotacoes).toHaveLength(1);
});

test("comentário geral do resumo vai junto no envio", async ({ page, validator }) => {
  await abrir(page, validator.url);
  await page.keyboard.press("r");
  await page.getByLabel(/Comentário geral/).fill("Nomes dos botões em pt-BR");
  await page.keyboard.press("Control+Enter");
  await expect(page.getByText("Respostas enviadas")).toBeVisible();
  const { stdout } = await validator.saida();
  expect(JSON.parse(stdout).comentario_geral).toBe("Nomes dos botões em pt-BR");
});
