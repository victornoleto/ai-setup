// Rodada 2: o dono envia, o agente responde e reabre na mesma pasta; a página que ficou esperando recarrega sozinha.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { S1, S2, abrir, bloco, cartoes, comentar, linha, resumo, sumario, topo } from "./ajuda";
import { expect, test } from "./servidor";

test("a página esperando recarrega na rodada 2, com as réplicas e o que mudou", async ({ page, review }) => {
  await abrir(page, review.url);
  await comentar(page, [bloco(S1, 0), "calculadora"], "Qual calculadora?");
  await comentar(page, [bloco(S2, 0), "sem legenda"], "Que legenda?");
  await page.keyboard.press("a");
  await expect(linha(page, 1)).toContainText("Aprovada");
  await page.keyboard.press("a");
  await expect(linha(page, 2)).toContainText("Aprovada");
  await page.keyboard.press("r");
  await page.keyboard.press("Control+Enter");
  await expect(page.getByRole("heading", { name: "Enviado" })).toBeVisible();
  await expect(page.getByText("Esperando a versão nova.")).toBeVisible();

  // o agente: lê o stdout, reescreve o texto (tirando "sem legenda"), responde a cada anotação e reabre
  const { codigo, stdout } = await review.saida();
  expect(codigo).toBe(0);
  const enviado = JSON.parse(stdout);
  expect(enviado).toMatchObject({ versao: 3, rodada: 1, veredito: "mudancas" });
  const [a1, a2] = enviado.anotacoes;
  const rodada2 = readFileSync(join(review.pasta, "rodada-2", "review.md"), "utf8");
  expect(rodada2).toContain("lida sem legenda");
  writeFileSync(join(review.pasta, "review.md"), rodada2.replace("lida sem legenda", "lida sem ajuda"));
  writeFileSync(join(review.pasta, "replicas.json"), JSON.stringify({
    rodada: 1,
    replicas: {
      [a1.id]: { estado: "feito", texto: "É a de LETF; o texto agora diz.", commit: "9f8e7d6" },
      [a2.id]: { estado: "respondido", texto: "Troquei por “sem ajuda”." },
    },
  }));
  await review.reabrir();

  // a mesma aba recarrega sozinha
  await expect(topo(page)).toContainText("Rodada 2", { timeout: 5000 });
  await expect(sumario(page).locator("[data-secao]")).toHaveCount(5);
  await expect(cartoes(page)).toHaveCount(2);
  const c1 = page.locator(`[data-anotacao="${a1.id}"]`);
  const c2 = page.locator(`[data-anotacao="${a2.id}"]`);
  await expect(c1).toContainText("Feito");
  await expect(c1).toContainText("9f8e7d6");
  await expect(c1).toContainText("É a de LETF; o texto agora diz.");
  await expect(c2).toContainText("Respondido");
  // o trecho que saiu do texto: a anotação fica solta, com o aviso
  await expect(c2).toContainText("o trecho não está mais no texto", { ignoreCase: true });
  await expect(c1).not.toContainText("o trecho não está mais no texto", { ignoreCase: true });
  // a seção intocada segue aprovada; a que mudou perde a aprovação; a nova avisa
  await expect(linha(page, 1)).toContainText("Aprovada");
  await expect(linha(page, 2)).toContainText("Mudou");
  await expect(linha(page, 4)).toContainText("Nova");
  await expect(linha(page, 4)).toContainText("Rótulo do botão de informação em português");
  await expect(topo(page)).toContainText("1 de 5 seções aprovadas");

  // sem pedido aberto: pendente. Responder ao agente reabre o pedido.
  await page.keyboard.press("r");
  await expect(resumo(page)).toContainText("Vai como: pendente");
  await page.keyboard.press("Escape");
  await c1.getByLabel("Responder ao agente na anotação 1").fill("Ainda não vi no texto");
  await page.keyboard.press("Control+Enter");
  await expect(c1).toContainText("Ainda não vi no texto");
  await page.keyboard.press("r");
  await expect(resumo(page)).toContainText("Vai como: com mudanças pedidas");

  // a rodada 2 envia de novo, com a conversa inteira
  await page.keyboard.press("Control+Enter");
  await expect(page.getByRole("heading", { name: "Enviado" })).toBeVisible();
  const segunda = JSON.parse((await review.saida()).stdout);
  expect(segunda).toMatchObject({ rodada: 2, veredito: "mudancas" });
  expect(segunda.anotacoes[0].conversa.map((m: { de: string }) => m.de)).toEqual(["dono", "agente", "dono"]);
});

test("aba fechada entre as rodadas: abrir de novo mostra a rodada 2", async ({ page, review }) => {
  await abrir(page, review.url);
  await page.keyboard.press("r");
  await page.keyboard.press("Control+Enter");
  await expect(page.getByRole("heading", { name: "Enviado" })).toBeVisible();
  await review.saida();
  await page.goto("about:blank");
  await review.reabrir();
  await abrir(page, review.url);
  await expect(topo(page)).toContainText("Rodada 2");
});
