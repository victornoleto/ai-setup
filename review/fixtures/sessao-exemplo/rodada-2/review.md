---
repositorio: /tmp
alvo: develop..feat/b110-estatisticas
patch: evidencias/alvo.diff
veredito: aprovar depois de conferir a tabela em 390 px
---
# Tabela de estatísticas legível e calculadora de LETF com estado na URL

Duas entregas do run de 2026-11-23, uma seção por commit. As decisões ficam no fim.

## Resumo

**Problema:** o cabeçalho da tabela de estatísticas abreviava as colunas ("Vol") e não dizia como o CAGR é
calculado. A calculadora de LETF perdia os valores ao recarregar a página.

**Como foi resolvido:** o cabeçalho ganhou os nomes por extenso e um botão de informação. A calculadora passou a
guardar os campos no fragmento da URL.

**O que conferir:** a tabela a 390 px e o link compartilhado da calculadora.

## a1b2c3d Cabeçalho da tabela de estatísticas

**O que mudou:** "Vol" virou "Volatility", e a coluna do CAGR ganhou um botão de informação.

**Por quê:** o card B-110 pede que a tabela seja lida sem legenda.

**O que resolve:** quem abre o resultado entende cada coluna sem sair da tela.

Na rodada 2 o rótulo do botão passou para o português, como você pediu.

Principal alteração: [stats-table.html:13](web/src/app/backtest/results/stats-table.html:13).

![Tabela de estatísticas, 1440, claro](evidencias/b110-1440-claro.svg)

![Tabela de estatísticas, 390, escuro](evidencias/b110-390-escuro.svg)

:::antes-depois
antes: evidencias/antes.svg
depois: evidencias/depois.svg
legenda: Cabeçalho da tabela, 1440, claro
:::

:::diff
arquivo: evidencias/stats.diff
legenda: O cabeçalho, linha a linha
:::

### Conferir

A tabela a 390 px, no tema escuro: o botão de informação não pode quebrar a linha do cabeçalho.

**Provado:** captura em 1440 e em 390. **Não verificado:** leitor de tela.

## d4e5f6a Calculadora de LETF guarda o estado na URL

**O que mudou:** os campos da calculadora vão para o fragmento da URL, e fragmento inválido volta ao padrão.

**Por quê:** o card B-107 pede link compartilhável. O texto do guia mudou junto, em
[docs/calculadoras.md](docs/calculadoras.md).

Principais alterações: [letf-url.ts:4-9](web/src/app/calc/letf-url.ts:4-9) e, sem mudança neste alvo,
[calc.component.ts:88](web/src/app/calc/calc.component.ts:88).

```diff
diff --git a/web/src/app/calc/letf-url.ts b/web/src/app/calc/letf-url.ts
--- /dev/null
+++ b/web/src/app/calc/letf-url.ts
@@ -0,0 +4,6 @@
+export function lerFragmento(hash: string): Estado {
+  const p = new URLSearchParams(hash.replace(/^#/, ""));
+  const l = Number(p.get("L"));
+  return { L: Number.isFinite(l) && l > 0 ? l : PADRAO.L };
+}
+
```

:::log
arquivo: evidencias/make-test.log
legenda: make test e make lint
:::

![Resultado da calculadora de LETF](evidencias/calc-letf.svg)

**Conferir:** abrir `/calculators/letf#L=abc&zzz=1`. Deve abrir com L = 3 e apagar `zzz` da URL.

## 9f8e7d6 Rótulo do botão de informação em português

**O que mudou:** o `aria-label` do botão virou "Como o CAGR é calculado".

**Por quê:** pedido seu na rodada 1.

Principal alteração: [stats-table.html:14](web/src/app/backtest/results/stats-table.html:14).

## Decisões

Só você decide; a recomendação vem primeiro. O contexto está no [Resumo](#resumo).

:::decidir
Nome do produto

Domínio `.com` livre e sem marca registrada parecida nas três.

- [ ] Backlens — Foca no backtest.
- [ ] Quantfolio — Curto; diz o público.
- [ ] Allocately — Foca em alocação; mais longo.
Recomendada: Quantfolio
:::

:::decidir
Subir o limite de portfólios por backtest de 5 para 10?

Hoje o contrato trava em 5 para todo plano; o 10/20 do Pro e do Pro+ não tem efeito.

- [ ] Não, manter 5
- [ ] Sim, 10 para Pro e 20 para Pro+ — Muda contrato e engine.
:::
