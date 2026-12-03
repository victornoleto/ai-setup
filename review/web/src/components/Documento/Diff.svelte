<script lang="ts">
  // Diff anotável por linha (molde: DiffViewer do plannotator review). Clique no número seleciona a linha,
  // Shift+clique estende no mesmo arquivo; a barra de anotação abre sobre a seleção.
  // Adição e remoção têm sinal (+/−), fundo e peso diferentes, nunca só cor.
  import Icon from "../Icon.svelte";
  import { anotador } from "../../lib/anotador.svelte";
  import type { ArquivoDiff, LinhaDiff } from "../../lib/tipos";

  // `bloco`: o índice do bloco de diff na seção. No modal do arquivo, `bloco` é null e `arquivo` é o caminho.
  // `linhaAlvo`: a linha (lado novo) que o link de código apontou. `semCabecalho`: o modal já mostra o caminho.
  let { arquivos, secao, bloco, arquivo = null, linhaAlvo, cheio = false, semCabecalho = false }: {
    arquivos: ArquivoDiff[]; secao: string; bloco: number | null; arquivo?: string | null; linhaAlvo?: number;
    cheio?: boolean; semCabecalho?: boolean;
  } = $props();
  // No modal valem as anotações do arquivo, venham do link de que seção vierem.
  const meu = (a: { secao: string; bloco: number | null; arquivo: string | null }) =>
    arquivo !== null ? a.arquivo === arquivo : a.secao === secao && a.bloco === bloco && a.arquivo === null;

  // Linhas de cada arquivo numa lista só (os cabeçalhos de hunk ficam entre elas).
  type Linha = LinhaDiff & { i: number };
  const blocos = $derived(
    arquivos.map((a) => {
      let i = 0;
      const hunks = a.hunks.map((h) => ({ cabecalho: h.cabecalho, linhas: h.linhas.map((l) => ({ ...l, i: i++ })) }));
      const todas = hunks.flatMap((h) => h.linhas);
      return {
        arquivo: a.arquivo,
        hunks,
        todas,
        mais: todas.filter((l) => l.tipo === "+").length,
        menos: todas.filter((l) => l.tipo === "-").length,
      };
    }),
  );

  const anotacoes = $derived(
    (anotador.estado?.anotacoes ?? []).flatMap((a) => (a.linhas && meu(a) ? [{ a, linhas: a.linhas, n: anotador.estado!.numero(a.id) }] : [])),
  );

  function lado(sel: Linha[]): "novo" | "antigo" {
    return sel.some((l) => l.novo !== null) ? "novo" : "antigo";
  }

  // Anotações que cobrem esta linha (pelo número do lado anotado).
  function marcas(arquivo: string, l: Linha) {
    return anotacoes.filter(({ linhas }) => {
      if (linhas.arquivo !== arquivo) return false;
      const num = linhas.lado === "novo" ? l.novo : l.antigo;
      return num !== null && num >= linhas.de && num <= linhas.ate;
    });
  }

  function selecionada(b: number, l: Linha): boolean {
    const d = anotador.pendente && meu(anotador.pendente) ? anotador.pendente.diff : undefined;
    return !!d && d.arquivo === b && l.i >= d.de && l.i <= d.ate;
  }

  function clicar(ev: MouseEvent, b: number, l: Linha) {
    if (anotador.editando) return;
    const atual = anotador.pendente && meu(anotador.pendente) ? anotador.pendente.diff : undefined;
    let [de, ate] = [l.i, l.i];
    if (ev.shiftKey && atual && atual.arquivo === b) [de, ate] = [Math.min(atual.de, l.i), Math.max(atual.ate, l.i)];
    const doArquivo = blocos[b];
    const sel = doArquivo.todas.slice(de, ate + 1);
    const ld = lado(sel);
    const nums = sel.map((x) => (ld === "novo" ? x.novo : x.antigo)).filter((n): n is number => n !== null);
    const linha = (ev.currentTarget as HTMLElement).closest("tr")!;
    const r = linha.getBoundingClientRect();
    anotador.aviso = null;
    anotador.pendente = {
      secao,
      bloco,
      arquivo,
      diff: { arquivo: b, de, ate },
      linhas: { arquivo: doArquivo.arquivo, lado: ld, de: Math.min(...nums), ate: Math.max(...nums) },
      trecho: sel.map((x) => `${x.tipo === " " ? " " : x.tipo}${x.texto}`).join("\n").slice(0, 4000),
      // A barra fica à direita da linha: os números à esquerda continuam livres para o Shift+clique.
      rect: { x: Math.max(r.left, r.right - 380), y: r.top, w: 360, h: r.height },
    };
  }
</script>

<div class="diff" class:cheio>
  {#each blocos as arq, b (b)}
    <div class="arquivo">
      {#if !semCabecalho}
        <div class="cab-arq"><span class="nome">{arq.arquivo}</span><span class="quiet conta">+{arq.mais} −{arq.menos}</span></div>
      {/if}
      <table>
        <tbody>
          {#each arq.hunks as h, hi (hi)}
            <tr class="hunk"><td colspan="3">{h.cabecalho}</td></tr>
            {#each h.linhas as l (l.i)}
              {@const ms = marcas(arq.arquivo, l)}
              {@const sel = selecionada(b, l)}
              <tr class="l {l.tipo === '+' ? 'add' : l.tipo === '-' ? 'rem' : ''}" class:sel class:anotada={ms.length > 0}
                class:ativa={ms.some(({ a }) => a.id === anotador.ativa)}
                class:alvo={linhaAlvo !== undefined && l.novo === linhaAlvo} data-alvo-linha={linhaAlvo !== undefined && l.novo === linhaAlvo ? "true" : undefined}
                data-anot-linha={ms.length && ms[0].linhas.de === (ms[0].linhas.lado === "novo" ? l.novo : l.antigo) ? ms[0].a.id : undefined}>
                <td class="num"><button data-linha-diff onclick={(e) => clicar(e, b, l)} aria-label="Selecionar linha {l.novo ?? l.antigo} de {arq.arquivo}"><span>{l.antigo ?? ""}</span><span>{l.novo ?? ""}</span></button></td>
                <td class="sinal" aria-hidden="true">{l.tipo === "-" ? "−" : l.tipo === "+" ? "+" : ""}</td>
                <td class="cod">{l.texto || " "}{#if ms.length}<span class="marca" title={ms.length === 1 ? "1 anotação" : `${ms.length} anotações`}><Icon name="comentario" size={11} />{ms.map((m) => m.n).join(",")}</span>{/if}</td>
              </tr>
            {/each}
          {/each}
        </tbody>
      </table>
    </div>
  {/each}
</div>

<style>
  .diff { max-height: 320px; overflow: auto; background: var(--page); font: 400 0.78rem/1.6 var(--mono); }
  .diff.cheio { max-height: none; height: 100%; }
  .arquivo + .arquivo { border-top: 1px solid var(--line); }
  .cab-arq { position: sticky; top: 0; z-index: 1; display: flex; justify-content: space-between; gap: 8px; padding: 6px 12px; background: var(--mist); border-bottom: 1px solid var(--line); font-weight: 500; }
  .nome { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .conta { white-space: nowrap; font-variant-numeric: tabular-nums; }
  table { border-collapse: collapse; width: 100%; }
  td { padding: 0; vertical-align: top; }
  .hunk td { padding: 2px 12px; color: var(--quiet); background: var(--paper); }
  .num { width: 1%; text-align: right; color: var(--quiet); user-select: none; }
  .num button { all: unset; display: flex; cursor: pointer; font-variant-numeric: tabular-nums; }
  .num span { min-width: 4ch; padding: 0 6px; text-align: right; }
  .num button:hover { color: var(--ink); background: var(--sel); }
  .num button:focus-visible { outline: 2px solid var(--pri); outline-offset: -2px; }
  .sinal { width: 1%; padding: 0 6px; user-select: none; font-weight: 700; }
  .cod { white-space: pre; padding-right: 12px; }
  .add { background: var(--sel); font-weight: 500; }
  .rem .cod { text-decoration: line-through; color: var(--quiet); }
  /* Seleção e anotação: barra grossa à esquerda + fundo lavanda; a marca tem ícone e número. */
  .l.sel td, .l.anotada td { background: var(--pri-soft); }
  .l.sel td:first-child, .l.anotada td:first-child { box-shadow: inset 3px 0 0 var(--pri); }
  .l.ativa td { background: color-mix(in oklch, var(--pri) 28%, transparent); }
  /* A linha do link: uma moldura, que não depende de cor e convive com a seleção. */
  .l.alvo td { box-shadow: inset 0 1px 0 var(--ink), inset 0 -1px 0 var(--ink); font-weight: 600; }
  .marca { display: inline-flex; align-items: center; gap: 3px; margin-left: 10px; padding: 0 6px; border-radius: 999px; background: var(--pri); color: var(--on-pri); font: 600 0.68rem/1.5 var(--sans); vertical-align: 1px; }
</style>
