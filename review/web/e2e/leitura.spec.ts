// A página de leitura a 1440: três colunas, anotação por trecho e por seção, aprovação e navegação.
import { S1, S2, S3, abrir, barra, bloco, cartoes, centroDe, disco, linha, painel, secao, selecionar, sumario, topo } from "./ajuda";
import { expect, test } from "./servidor";

test("abre em três colunas", async ({ page, review }) => {
  await abrir(page, review.url);
  await expect(sumario(page).locator("[data-secao]")).toHaveCount(4);
  await expect(linha(page, 1)).toHaveAttribute("aria-current", "true");
  await expect(painel(page)).toBeVisible();
  expect((await page.getByRole("complementary", { name: "Sumário" }).boundingBox())!.width).toBe(248);
  expect((await painel(page).boundingBox())!.width).toBe(320);
  await expect(topo(page)).toContainText("0 de 4 seções aprovadas");
  await expect(topo(page)).toContainText("develop..feat/b110-estatisticas");
});

test("comenta uma palavra", async ({ page, review }) => {
  await abrir(page, review.url);
  const c = await centroDe(page, [bloco(S1, 0), "calculadora"]);
  await page.mouse.dblclick(c.x, c.y);
  await expect(barra(page)).toBeVisible();
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre o trecho").fill("Qual calculadora?");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page)).toHaveCount(1);
  await expect(cartoes(page).first()).toContainText("Comentário");
  await expect(cartoes(page).first().locator("blockquote")).toHaveText("calculadora");
  await expect(cartoes(page).first()).toContainText("Qual calculadora?");
  await expect(linha(page, 1)).toHaveAccessibleName(/1 anotação/);
  await expect(linha(page, 2)).not.toHaveAccessibleName(/anotaç/);
  const an = disco(review.pasta).anotacoes[0];
  expect(an).toMatchObject({ tipo: "comentario", secao: S1, bloco: 0, arquivo: null, trecho: "calculadora" });
  expect(an.ancora.ate - an.ancora.de).toBe("calculadora".length);
  expect(an.conversa).toMatchObject([{ de: "dono", texto: "Qual calculadora?", rodada: 1 }]);
});

test("pergunta", async ({ page, review }) => {
  await abrir(page, review.url);
  await selecionar(page, [bloco(S1, 0), "guardar os campos no fragmento da URL"]);
  await page.keyboard.press("q");
  await page.getByLabel("Pergunta sobre o trecho").fill("E se o fragmento passar de 2 mil caracteres?");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page).first()).toContainText("Pergunta");
  await expect(cartoes(page).first()).toContainText("E se o fragmento passar de 2 mil caracteres?");
  expect(disco(review.pasta).anotacoes[0]).toMatchObject({ tipo: "pergunta", trecho: "guardar os campos no fragmento da URL" });
});

test("risca uma frase", async ({ page, review }) => {
  await abrir(page, review.url);
  await selecionar(page, [bloco(S1, 0), "o link compartilhado da calculadora"]);
  await expect(barra(page)).toBeVisible();
  await page.keyboard.press("d");
  await expect(cartoes(page)).toHaveCount(1);
  await expect(cartoes(page).first()).toContainText("Riscar");
  await expect(page.getByRole("dialog")).toHaveCount(0); // gravou sem popover
  expect(disco(review.pasta).anotacoes[0]).toMatchObject({ tipo: "riscar", trecho: "o link compartilhado da calculadora", conversa: [] });
});

test("joinha", async ({ page, review }) => {
  await abrir(page, review.url);
  await selecionar(page, [bloco(S1, 0), "nomes por extenso"]);
  await page.keyboard.press("l");
  await expect(cartoes(page)).toHaveCount(1);
  await expect(cartoes(page).first()).toContainText("Joinha");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.locator("[data-marca-joinha]")).toHaveCount(1); // o ícone na margem
  expect(disco(review.pasta).anotacoes[0]).toMatchObject({ tipo: "joinha", trecho: "nomes por extenso", conversa: [] });
});

test("comenta a seção", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S1).getByRole("button", { name: "Comentar a seção" }).click();
  await page.getByLabel("Comentário sobre a seção").fill("Falta dizer o prazo");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page)).toHaveCount(1);
  await expect(cartoes(page).first()).toContainText("Seção inteira");
  await expect(cartoes(page).first()).toContainText("Falta dizer o prazo");
  await expect(cartoes(page).first().locator("blockquote")).toHaveCount(0);
  const an = disco(review.pasta).anotacoes[0];
  expect(an).toMatchObject({ tipo: "comentario", secao: S1, bloco: null, arquivo: null });
  expect(an.trecho).toBeUndefined();
});

test("aprova com A", async ({ page, review }) => {
  await abrir(page, review.url);
  await expect(linha(page, 1)).toContainText("Espera");
  await page.keyboard.press("a");
  await expect(linha(page, 1)).toContainText("Aprovada");
  await expect(topo(page)).toContainText("1 de 4 seções aprovadas");
  await expect(linha(page, 2)).toHaveAttribute("aria-current", "true");
  await expect(secao(page, S2).getByRole("heading", { level: 2 })).toBeInViewport();
  expect(disco(review.pasta).secoes[S1].estado).toBe("aprovada");
  // desfazer pelo botão da seção
  await secao(page, S1).getByRole("button", { name: /desfazer/ }).click();
  await expect(linha(page, 1)).toContainText("Espera");
  expect(disco(review.pasta).secoes[S1]).toBeUndefined();
});

test("o sumário acompanha a rolagem", async ({ page, review }) => {
  await abrir(page, review.url);
  await secao(page, S3).evaluate((el) => el.scrollIntoView({ block: "start" }));
  await expect(linha(page, 3)).toHaveAttribute("aria-current", "true");
  await expect(linha(page, 1)).not.toHaveAttribute("aria-current", "true");
  await secao(page, S1).evaluate((el) => el.scrollIntoView({ block: "start" }));
  await expect(linha(page, 1)).toHaveAttribute("aria-current", "true");
});

test("J e K trocam de seção", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("j");
  await expect(linha(page, 2)).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("j");
  await page.keyboard.press("j");
  await expect(linha(page, 4)).toHaveAttribute("aria-current", "true");
  await expect(page.getByRole("heading", { level: 2, name: "Decisões" })).toBeInViewport();
  await page.keyboard.press("j"); // já é a última
  await page.keyboard.press("k");
  await expect(linha(page, 3)).toHaveAttribute("aria-current", "true");
  await expect(sumario(page).locator('[aria-current="true"]')).toHaveCount(1);
});

test("clicar no sumário leva à seção e ao subtítulo", async ({ page, review }) => {
  await abrir(page, review.url);
  await linha(page, 3).click();
  await expect(linha(page, 3)).toHaveAttribute("aria-current", "true");
  await sumario(page).getByRole("button", { name: "Conferir" }).click();
  await expect(page.getByRole("heading", { level: 3, name: "Conferir" })).toBeInViewport();
  await expect(linha(page, 2)).toHaveAttribute("aria-current", "true");
});

test("tecla dentro do campo não dispara atalho", async ({ page, review }) => {
  await abrir(page, review.url);
  const campo = painel(page).getByLabel("Comentário geral");
  await campo.click();
  await page.keyboard.type("ajr");
  await expect(campo).toHaveValue("ajr");
  await expect(page.getByText("Teclado pausado")).toBeVisible();
  await expect(linha(page, 1)).toHaveAttribute("aria-current", "true");
  await expect(topo(page)).toContainText("0 de 4 seções aprovadas");
  await page.keyboard.press("Escape");
  await expect(page.getByText("Teclado ativo")).toBeVisible();
});

test("recarregar mantém tudo", async ({ page, review }) => {
  await abrir(page, review.url);
  await selecionar(page, [bloco(S1, 0), "nomes por extenso"]);
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre o trecho").fill("Quais nomes?");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page)).toHaveCount(1);
  await page.keyboard.press("a");
  await expect(linha(page, 1)).toContainText("Aprovada");
  await painel(page).getByLabel("Comentário geral").fill("Boa entrega");
  await painel(page).getByLabel("Comentário geral").blur();
  await expect.poll(() => disco(review.pasta).comentario_geral).toBe("Boa entrega");
  await page.reload();
  await expect(cartoes(page)).toHaveCount(1);
  await expect(cartoes(page).first()).toContainText("Quais nomes?");
  await expect(linha(page, 1)).toContainText("Aprovada");
  await expect(linha(page, 2)).toHaveAttribute("aria-current", "true"); // abre na primeira que falta
  await expect(painel(page).getByLabel("Comentário geral")).toHaveValue("Boa entrega");
});

test("o atalho está no nome acessível", async ({ page, review }) => {
  await abrir(page, review.url);
  await expect(page.getByRole("button", { name: "Aprovar seção (A)" })).toHaveCount(4);
  await expect(page.getByRole("button", { name: "Aprovar seção (A)" }).first()).toBeVisible();
});

test("editar e remover no cartão", async ({ page, review }) => {
  await abrir(page, review.url);
  await selecionar(page, [bloco(S1, 0), "nomes por extenso"]);
  await page.keyboard.press("c");
  await page.getByLabel("Comentário sobre o trecho").fill("Quais?");
  await page.keyboard.press("Control+Enter");
  await cartoes(page).first().getByRole("button", { name: "Editar anotação 1" }).click();
  await cartoes(page).first().getByLabel("Editar o texto").fill("Quais nomes, exatamente?");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page).first()).toContainText("Quais nomes, exatamente?");
  expect(disco(review.pasta).anotacoes[0].conversa).toMatchObject([{ de: "dono", texto: "Quais nomes, exatamente?" }]);
  await cartoes(page).first().getByRole("button", { name: "Remover anotação 1" }).click();
  await expect(cartoes(page)).toHaveCount(0);
  expect(disco(review.pasta).anotacoes).toEqual([]);
});

test("link de seção rola até ela; link de código pede o arquivo", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("j");
  await page.keyboard.press("j");
  await page.keyboard.press("j");
  await secao(page, "decisoes").getByRole("link", { name: "Resumo" }).click();
  await expect(linha(page, 1)).toHaveAttribute("aria-current", "true");
  const link = secao(page, S2).getByRole("button", { name: "stats-table.html:13" });
  await expect(link).toHaveAttribute("data-caminho", "web/src/app/backtest/results/stats-table.html");
  await expect(link).toHaveAttribute("data-linha", "13");
});

// Review Focus 5
test("seleção que atravessa uma evidência mostra o aviso", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("j");
  await selecionar(page, [bloco(S2, 0), "O que mudou"], [bloco(S2, 5), "Provado"]);
  await expect(page.getByText("Selecione dentro de um bloco só")).toBeVisible();
  await expect(barra(page)).toHaveCount(0);
  await page.keyboard.press("c");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  // a seleção dentro de um bloco volta a anotar
  await selecionar(page, [bloco(S2, 0), "O que mudou"]);
  await expect(barra(page)).toBeVisible();
  await expect(page.getByText("Selecione dentro de um bloco só")).toHaveCount(0);
});
