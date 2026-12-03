// Evidências (galeria, região, linhas do diff, log), decisão e o modal do arquivo aberto por link de código.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { S2, S3, S4, STATS, abrir, bloco, cartoes, disco, linha, painel, secao, selecionar, topo } from "./ajuda";
import { expect, test } from "./servidor";

const galeria = (page: Page) => page.locator(".palco-galeria .fancybox__container");
const contador = (page: Page) => galeria(page).locator(".f-counter");
const modal = (page: Page) => page.getByRole("dialog", { name: /^Arquivo/ });
const LETF = "web/src/app/calc/letf-url.ts";

test("E abre a galeria da seção, → troca, Esc fecha", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("e"); // a seção Resumo não tem evidência
  await expect(galeria(page)).toHaveCount(0);
  await page.keyboard.press("j");
  await page.keyboard.press("e");
  await expect(galeria(page)).toBeVisible();
  await expect(contador(page)).toHaveText(/1\s*\/\s*4/);
  await page.keyboard.press("ArrowRight");
  await expect(contador(page)).toHaveText(/2\s*\/\s*4/);
  // com a galeria aberta, aprovar e trocar de seção ficam desligados
  await page.keyboard.press("a");
  await page.keyboard.press("j");
  await expect(topo(page)).toContainText("0 de 4 seções aprovadas");
  await expect(linha(page, 2)).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("Escape");
  await expect(galeria(page)).toHaveCount(0);
});

test("com a galeria aberta as anotações seguem visíveis e editáveis", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S2).getByRole("button", { name: "Ampliar: Tabela de estatísticas, 390, escuro" }).click();
  await expect(contador(page)).toHaveText(/2\s*\/\s*4/);
  const campo = painel(page).getByLabel("Comentário geral");
  await campo.click();
  await page.keyboard.type("jk a nada disso navega");
  await expect(campo).toHaveValue("jk a nada disso navega");
  await expect(contador(page)).toHaveText(/2\s*\/\s*4/);
  await page.keyboard.press("Escape"); // só sai do campo
  await expect(galeria(page)).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(contador(page)).toHaveText(/1\s*\/\s*4/);
});

test("clicar na imagem abre a galeria; fechar devolve o foco", async ({ page, review }) => {
  await abrir(page, review.url);
  const ampliar = secao(page, S3).getByRole("button", { name: "Ampliar: Resultado da calculadora de LETF" });
  await ampliar.focus();
  await page.keyboard.press("Enter");
  await expect(contador(page)).toHaveText(/3\s*\/\s*3/);
  await page.keyboard.press("Escape");
  await expect(galeria(page)).toHaveCount(0);
  await expect(ampliar).toBeFocused();
  await secao(page, S3).getByRole("img", { name: "Resultado da calculadora de LETF" }).click();
  await expect(contador(page)).toHaveText(/3\s*\/\s*3/);
});

test("imagem abre na galeria e aceita região", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("j");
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
  await expect(page.getByRole("button", { name: /Riscar/ })).toHaveCount(0); // região não tem trecho para riscar
  await page.getByLabel("Comentário sobre a região").fill("Corta o rodapé");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page)).toHaveCount(1);
  await expect(cartoes(page).first()).toContainText("Tabela de estatísticas, 1440, claro · região");
  const an = disco(review.pasta).anotacoes[0];
  expect(an).toMatchObject({ tipo: "comentario", secao: S2, bloco: 1, arquivo: null });
  expect(an.regiao.x).toBeCloseTo(0.2, 1);
  expect(an.regiao.w).toBeCloseTo(0.3, 1);
  expect(an.regiao.h).toBeCloseTo(0.4, 1);
  await expect(page.locator("[data-regiao-camada] .reg")).toHaveCount(1);
  // o cartão reabre a imagem na região
  await page.keyboard.press("Escape");
  await expect(galeria(page)).toHaveCount(0);
  await cartoes(page).first().getByTitle("Mostrar no documento").click();
  await expect(contador(page)).toHaveText(/1\s*\/\s*4/);
  await expect(page.locator("[data-regiao-camada] .reg")).toHaveCount(1);
});

test("antes e depois alterna Lado a lado e Deslizante", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S2).getByRole("button", { name: "Ampliar: Cabeçalho da tabela, 1440, claro" }).click();
  const g = galeria(page);
  await expect(contador(page)).toHaveText(/3\s*\/\s*4/);
  await expect(g.getByRole("img", { name: "Cabeçalho da tabela, 1440, claro — antes" })).toBeVisible();
  await g.getByRole("radio", { name: "Deslizante" }).click();
  await expect(g.getByRole("slider", { name: "Deslizar entre antes e depois" })).toBeVisible();
  await g.getByRole("radio", { name: "Lado a lado" }).click();
  await expect(g.getByRole("slider")).toHaveCount(0);
});

test("diff do texto aceita anotação por linha", async ({ page, review }) => {
  await abrir(page, review.url);
  const diff = secao(page, S2).locator('[data-evidencia="4"]');
  await diff.getByRole("button", { name: `Selecionar linha 13 de ${STATS}` }).first().click();
  await diff.getByRole("button", { name: `Selecionar linha 14 de ${STATS}` }).click({ modifiers: ["Shift"] });
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre as linhas").fill("Falta o aria-describedby");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page).first()).toContainText("stats-table.html:13–14");
  const an = disco(review.pasta).anotacoes[0];
  expect(an).toMatchObject({ secao: S2, bloco: 4, arquivo: null, linhas: { arquivo: STATS, lado: "novo", de: 13, ate: 14 } });
  expect(an.trecho).toContain("+  <th>Volatility</th>");
  await expect(diff.locator("tr.anotada")).toHaveCount(2); // +13 e +14; a linha removida não tem número novo
  // joinha numa linha vale; a marca da linha traz o número do cartão
  await diff.getByRole("button", { name: `Selecionar linha 15 de ${STATS}` }).click();
  await page.keyboard.press("l");
  await expect(cartoes(page)).toHaveCount(2);
  expect(disco(review.pasta).anotacoes[1]).toMatchObject({ tipo: "joinha", linhas: { de: 15, ate: 15 } });
});

test("log aceita anotação de trecho", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("j");
  await page.keyboard.press("j");
  await expect(page.locator(bloco(S3, 2))).toContainText("412 passed");
  await selecionar(page, [bloco(S3, 2), "412 passed"]);
  await page.keyboard.press("q");
  await page.getByLabel("Pergunta sobre o trecho").fill("Eram 410 ontem?");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page).first()).toContainText("make test e make lint");
  expect(disco(review.pasta).anotacoes[0]).toMatchObject({ tipo: "pergunta", secao: S3, bloco: 2, trecho: "412 passed" });
});

test("decidir: escolher grava na hora, a recomendada vem primeiro, e dá para desfazer", async ({ page, review }) => {
  await abrir(page, review.url);
  const nome = secao(page, S4).locator('[data-decisao="nome-do-produto"]');
  const limite = secao(page, S4).locator('[data-decisao="subir-o-limite-de-portfolios-por-backtest-de-5-para-10"]');
  await expect(nome.getByRole("radio").first()).toContainText("Quantfolio");
  await expect(nome.getByRole("radio").first()).toContainText("Recomendada");
  await expect(nome).toContainText("Espera você");
  await nome.getByRole("radio", { name: /Backlens/ }).click();
  await expect(nome.getByRole("radio", { name: /Backlens/ })).toHaveAttribute("aria-checked", "true");
  await expect(nome).toContainText("Decidido");
  expect(disco(review.pasta).decisoes["nome-do-produto"]).toMatchObject({ opcao: "backlens", texto: "", rodada: 1 });
  // só texto também decide
  await limite.getByRole("textbox").fill("Depende do custo da engine");
  await limite.getByRole("textbox").blur();
  await expect(limite).toContainText("Você respondeu por escrito");
  expect(disco(review.pasta).decisoes["subir-o-limite-de-portfolios-por-backtest-de-5-para-10"]).toMatchObject({ opcao: null, texto: "Depende do custo da engine" });
  await nome.getByRole("button", { name: "Desfazer" }).click();
  await expect(nome).toContainText("Espera você");
  expect(disco(review.pasta).decisoes["nome-do-produto"]).toBeUndefined();
});

test("link de código abre o modal na linha", async ({ page, review }) => {
  await abrir(page, review.url);
  const link = secao(page, S2).getByRole("button", { name: "stats-table.html:13" });
  await link.click();
  const m = modal(page);
  await expect(m).toBeVisible();
  await expect(m).toContainText(STATS);
  await expect(m).toContainText("+2 −1");
  await expect(m.getByText("1 de 3")).toBeVisible();
  await expect(m.locator('tr[data-alvo-linha="true"]')).toContainText("Volatility");
  await expect(m.locator('tr[data-alvo-linha="true"]')).toBeInViewport();
  await expect(m.getByRole("link", { name: "Abrir no editor" })).toHaveAttribute("href", `vscode://file/tmp/${STATS}:13`);
  await expect(painel(page)).toBeVisible(); // as anotações continuam à vista

  await m.getByRole("button", { name: `Selecionar linha 14 de ${STATS}` }).click();
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre a linha").fill("O botão precisa de type");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page).first()).toContainText("stats-table.html:14");
  expect(disco(review.pasta).anotacoes[0]).toMatchObject({
    secao: S2, bloco: null, arquivo: STATS, linhas: { arquivo: STATS, lado: "novo", de: 14, ate: 14 },
  });
  await expect(m.locator("tr.anotada")).toHaveCount(1);

  await m.getByLabel("Comentário sobre este arquivo").fill("Vale um teste de snapshot");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page)).toHaveCount(2);
  await expect(cartoes(page).nth(1)).toContainText("stats-table.html · arquivo inteiro");
  const doArquivo = disco(review.pasta).anotacoes[1];
  expect(doArquivo).toMatchObject({ tipo: "comentario", secao: S2, bloco: null, arquivo: STATS });
  expect(doArquivo.linhas).toBeUndefined();
  await expect(m.getByLabel("Comentário sobre este arquivo")).toHaveValue("");

  await page.keyboard.press("Escape"); // sai do campo
  await expect(m).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(m).toContainText(LETF);
  await expect(m.getByText("2 de 3")).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(m).toContainText(STATS);
  // o cartão da linha leva de volta a ela, mesmo com outro arquivo aberto
  await m.getByRole("button", { name: "Próximo arquivo" }).click();
  await cartoes(page).first().getByTitle("Mostrar no documento").click();
  await expect(m).toContainText(STATS);
  await page.keyboard.press("Escape");
  await expect(m).toHaveCount(0);
  await expect(link).toBeFocused();
});

test("o link com intervalo abre na primeira linha; o arquivo renomeado aparece pelo nome novo", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S3).getByRole("button", { name: "letf-url.ts:4-9" }).click();
  await expect(modal(page)).toContainText(LETF);
  await expect(modal(page).locator('tr[data-alvo-linha="true"]')).toContainText("lerFragmento");
  await page.keyboard.press("Escape");
  await secao(page, S3).getByRole("button", { name: "docs/calculadoras.md" }).click();
  await expect(modal(page)).toContainText("docs/calculadoras.md");
  await expect(modal(page)).toContainText("+1 −1");
  await expect(modal(page).getByRole("link", { name: "Abrir no editor" })).toHaveAttribute("href", "vscode://file/tmp/docs/calculadoras.md:1");
});

test("arquivo fora do patch", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S3).getByRole("button", { name: "calc.component.ts:88" }).click();
  const m = modal(page);
  await expect(m).toContainText("web/src/app/calc/calc.component.ts");
  await expect(m).toContainText("Sem alteração neste alvo");
  await expect(m.getByRole("link", { name: "Abrir no editor" })).toHaveAttribute("href", "vscode://file/tmp/web/src/app/calc/calc.component.ts:88");
  // ainda dá para comentar o arquivo
  await m.getByLabel("Comentário sobre este arquivo").fill("Por que não mudou?");
  await page.keyboard.press("Control+Enter");
  expect(disco(review.pasta).anotacoes[0]).toMatchObject({ secao: S3, bloco: null, arquivo: "web/src/app/calc/calc.component.ts" });
});

test.describe("sem repositorio no front matter", () => {
  // valor que é função: o Playwright só o aceita embrulhado numa fixture
  test.use({
    // eslint-disable-next-line no-empty-pattern
    preparar: async ({}, use) => {
      await use((pasta) => {
        const arq = join(pasta, "review.md");
        writeFileSync(arq, readFileSync(arq, "utf8").replace(/^repositorio: .*\n/m, ""));
      });
    },
  });

  test("não há botão do editor", async ({ page, review }) => {
    await abrir(page, review.url);
    await secao(page, S2).getByRole("button", { name: "stats-table.html:13" }).click();
    await expect(modal(page)).toContainText(STATS);
    await expect(modal(page).getByRole("link", { name: "Abrir no editor" })).toHaveCount(0);
  });
});

test.describe("link para uma linha que o alvo não mudou", () => {
  test.use({
    // eslint-disable-next-line no-empty-pattern
    preparar: async ({}, use) => {
      await use((pasta) => {
        const arq = join(pasta, "review.md");
        writeFileSync(arq, readFileSync(arq, "utf8").replace(`[stats-table.html:13](${STATS}:13)`, `[stats-table.html:200](${STATS}:200)`));
      });
    },
  });

  test("o modal mostra o diff do arquivo e avisa que a linha não está nele", async ({ page, review }) => {
    await abrir(page, review.url);
    await secao(page, S2).getByRole("button", { name: "stats-table.html:200" }).click();
    await expect(modal(page)).toContainText("+2 −1");
    await expect(modal(page).getByRole("note")).toContainText("A linha 200 não mudou neste alvo");
    await expect(modal(page).locator('tr[data-alvo-linha="true"]')).toHaveCount(0);
    await expect(modal(page).getByRole("link", { name: "Abrir no editor" })).toHaveAttribute("href", /stats-table\.html:200$/);
    // trocar de arquivo tira o aviso: ele era da linha do link
    await page.keyboard.press("ArrowRight");
    await expect(modal(page).getByRole("note")).toHaveCount(0);
  });
});
