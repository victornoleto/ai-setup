// O Resumo: contagens, a frase "Vai como", aprovar o que falta, o rótulo do primário, o envio e o tema.
import { S1, S2, S3, S4, abrir, barra, bloco, cartoes, comentar, conta, decidirTudo, decisao, disco, linha, NOME, painel, resumo, secao, selecionar, topo } from "./ajuda";
import { expect, test } from "./servidor";

test("R abre o resumo com as contagens e a lista dos pedidos", async ({ page, review }) => {
  await abrir(page, review.url);
  await comentar(page, [bloco(S1, 0), "calculadora"], "Qual calculadora?");
  await selecionar(page, [bloco(S1, 0), "guardar os campos no fragmento da URL"]);
  await page.keyboard.press("q");
  await page.getByLabel("Pergunta sobre o trecho").fill("E se o fragmento passar de 2 mil caracteres?");
  await page.keyboard.press("Control+Enter");
  await expect(cartoes(page)).toHaveCount(2);
  await selecionar(page, [bloco(S1, 0), "o link compartilhado da calculadora"]);
  await expect(barra(page)).toBeVisible();
  await page.keyboard.press("d");
  await expect(cartoes(page)).toHaveCount(3);
  await selecionar(page, [bloco(S1, 0), "nomes por extenso"]);
  await expect(barra(page)).toBeVisible();
  await page.keyboard.press("l");
  await expect(cartoes(page)).toHaveCount(4);
  await page.keyboard.press("a");
  await expect(linha(page, 1)).toContainText("Aprovada");
  await decisao(page, NOME).getByRole("radio", { name: /Backlens/ }).click();
  await expect(decisao(page, NOME)).toContainText("Decidido");

  await page.keyboard.press("r");
  await expect(resumo(page)).toBeVisible();
  await expect(conta(page, "secoes")).toContainText("1 de 4 aprovadas");
  await expect(conta(page, "secoes")).toContainText("3 faltando");
  await expect(conta(page, "pedidos")).toContainText("3 abertos");
  await expect(conta(page, "pedidos")).toContainText("1 comentário, 1 pergunta, 1 risco");
  await expect(conta(page, "joinhas")).toContainText("1");
  await expect(conta(page, "decisoes")).toContainText("1 de 2 respondidas");
  const pedidos = resumo(page).getByRole("list", { name: "Pedidos abertos" }).getByRole("listitem");
  await expect(pedidos).toHaveCount(3); // a joinha não é pedido
  await expect(pedidos.nth(0)).toContainText("Qual calculadora?");
  await expect(pedidos.nth(2)).toContainText("o link compartilhado da calculadora");
  // o pedido leva ao trecho, de volta ao documento
  await pedidos.nth(0).getByRole("button").click();
  await expect(resumo(page)).toHaveCount(0);
  await expect(linha(page, 1)).toHaveAttribute("aria-current", "true");
});

test("a frase diz como a revisão vai: pendente, com mudanças pedidas, aprovada", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("r");
  await expect(resumo(page)).toContainText("Vai como: pendente");
  await expect(resumo(page)).toContainText("faltam 4 seções e 2 decisões");
  await page.keyboard.press("Escape");
  await expect(resumo(page)).toHaveCount(0);

  await comentar(page, [bloco(S1, 0), "calculadora"], "Qual calculadora?");
  await page.keyboard.press("r");
  await expect(resumo(page)).toContainText("Vai como: com mudanças pedidas");
  await expect(resumo(page)).toContainText("1 pedido aberto");
  await page.keyboard.press("Escape");

  await cartoes(page).first().getByRole("button", { name: "Remover anotação 1" }).click();
  await expect(cartoes(page)).toHaveCount(0);
  await decidirTudo(page);
  for (const [i, id] of [S1, S2, S3, S4].entries()) {
    await secao(page, id).getByRole("button", { name: "Aprovar seção (A)" }).click();
    await expect(linha(page, i + 1)).toContainText("Aprovada");
  }
  // a última aprovação abre o resumo sozinha
  await expect(resumo(page)).toContainText("Vai como: aprovada");
  await expect(resumo(page).getByRole("button", { name: /Aprovar .* que falta/ })).toHaveCount(0);
});

test("Aprovar as seções que faltam aprova e muda a frase", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("a");
  await expect(linha(page, 1)).toContainText("Aprovada");
  await page.keyboard.press("a");
  await expect(linha(page, 2)).toContainText("Aprovada");
  await decidirTudo(page);
  await page.keyboard.press("r");
  await expect(resumo(page)).toContainText("Vai como: pendente");
  await resumo(page).getByRole("button", { name: "Aprovar as 2 seções que faltam" }).click();
  await expect(resumo(page)).toContainText("Vai como: aprovada");
  await expect(conta(page, "secoes")).toContainText("4 de 4 aprovadas");
  await expect(resumo(page).getByRole("button", { name: /que falta/ })).toHaveCount(0);
  expect(Object.keys(disco(review.pasta).secoes)).toHaveLength(4);
});

test("com pedido aberto o resumo não oferece aprovar o que falta", async ({ page, review }) => {
  await abrir(page, review.url);
  await comentar(page, [bloco(S1, 0), "calculadora"], "Qual calculadora?");
  await page.keyboard.press("r");
  await expect(conta(page, "secoes")).toContainText("0 de 4 aprovadas");
  await expect(resumo(page).getByRole("button", { name: /que falta/ })).toHaveCount(0);
});

test("o primário do topo diz Aprovar entrega sem pendência e Enviar anotações com", async ({ page, review }) => {
  await abrir(page, review.url);
  // duas decisões sem resposta: ainda não é aprovar
  await expect(topo(page).getByRole("button", { name: "Enviar anotações (R)" })).toBeVisible();
  await decidirTudo(page);
  await expect(topo(page).getByRole("button", { name: "Aprovar entrega (R)" })).toBeVisible();
  await comentar(page, [bloco(S1, 0), "calculadora"], "Qual calculadora?");
  await expect(topo(page).getByRole("button", { name: "Enviar anotações (R)" })).toBeVisible();
  await topo(page).getByRole("button", { name: "Enviar anotações (R)" }).click();
  await expect(resumo(page)).toBeVisible();
});

test("Ctrl+Enter no resumo envia e o processo sai com o JSON", async ({ page, review }) => {
  await abrir(page, review.url);
  await comentar(page, [bloco(S1, 0), "calculadora"], "Qual calculadora?");
  await page.keyboard.press("a");
  await expect(linha(page, 1)).toContainText("Aprovada");
  await page.keyboard.press("r");
  await resumo(page).getByLabel("Comentário geral").fill("Boa entrega");
  await page.keyboard.press("Control+Enter");
  await expect(page.getByRole("heading", { name: "Enviado" })).toBeVisible();
  await expect(page.getByText("Esperando a versão nova.")).toBeVisible();
  await expect(page.getByText("Se a página não voltar, o comando abre outra aba.")).toBeVisible();
  const { codigo, stdout } = await review.saida();
  expect(codigo).toBe(0);
  const doc = JSON.parse(stdout);
  expect(doc).toMatchObject({ versao: 3, rodada: 1, veredito: "mudancas", comentario_geral: "Boa entrega" });
  expect(doc.enviado_em).not.toBeNull();
  expect(doc.secoes[S1].estado).toBe("aprovada");
  expect(doc.anotacoes).toHaveLength(1);
  expect(doc.anotacoes[0]).toMatchObject({ tipo: "comentario", secao: S1, trecho: "calculadora", conversa: [{ de: "dono", texto: "Qual calculadora?" }] });
  expect(doc).toEqual(disco(review.pasta));
});

test("o botão Enviar do resumo envia", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("r");
  await resumo(page).getByRole("button", { name: /^Enviar/ }).click();
  await expect(page.getByRole("heading", { name: "Enviado" })).toBeVisible();
  const { codigo, stdout } = await review.saida();
  expect(codigo).toBe(0);
  expect(JSON.parse(stdout).veredito).toBe("pendente");
});

test("no resumo as teclas de leitura ficam desligadas e Voltar volta", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("r");
  await expect(resumo(page)).toBeVisible();
  await page.keyboard.press("a");
  await page.keyboard.press("j");
  await expect(conta(page, "secoes")).toContainText("0 de 4 aprovadas");
  await resumo(page).getByRole("button", { name: /^Voltar/ }).click();
  await expect(resumo(page)).toHaveCount(0);
  await expect(linha(page, 1)).toHaveAttribute("aria-current", "true");
  await expect(painel(page)).toBeVisible();
});

test("tema escuro troca data-theme", async ({ page, review }) => {
  await abrir(page, review.url);
  const antes = await page.evaluate(() => document.documentElement.dataset.theme);
  await page.getByRole("button", { name: /Mudar para tema/ }).click();
  const depois = await page.evaluate(() => document.documentElement.dataset.theme);
  expect(depois).not.toBe(antes);
  expect(["light", "dark"]).toContain(depois);
});
