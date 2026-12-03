<script lang="ts">
  // Um segmento por seção, na ordem do documento: cheio = aprovada, listrado = mudou ou nova, âmbar = espera você.
  // A legenda diz o mesmo em palavras.
  import { estadoSelo, type Selo } from "../../lib/regras";
  import type { Progresso } from "../../lib/estado.svelte";
  import type { Secao } from "../../lib/tipos";

  let { p, secoes }: { p: Progresso; secoes: Secao[] } = $props();
  const selos = $derived(secoes.map((s) => estadoSelo(s)));
  const conta = (s: Selo) => selos.filter((x) => x === s).length;
  const legenda = $derived(
    ([
      ["aprovada", "aprovada", "aprovadas"],
      ["mudou", "mudou", "mudaram"],
      ["nova", "nova", "novas"],
      ["espera", "espera você", "esperam você"],
    ] as const).flatMap(([s, um, varios]) => (conta(s) ? [`${conta(s)} ${conta(s) === 1 ? um : varios}`] : [])),
  );
</script>

<div class="prog">
  <div class="linha">
    <span class="rotulo">Seções</span>
    <span class="conta"><strong>{p.aprovadas}</strong> de {p.total}</span>
  </div>
  <div class="barra" aria-hidden="true">
    {#each selos as s, i (i)}<span class="seg {s}"></span>{/each}
  </div>
  <p class="quiet legenda">{legenda.join(" · ")}</p>
</div>

<style>
  .prog { display: flex; flex-direction: column; gap: 8px; padding: 14px 16px 12px; border-bottom: 1px solid var(--line); }
  .linha { display: flex; justify-content: space-between; align-items: baseline; font-size: 0.8125rem; font-variant-numeric: tabular-nums; }
  .rotulo { font-weight: 600; }
  strong { font-weight: 600; }
  .barra { display: flex; height: 6px; gap: 2px; }
  .seg { flex: 1; border-radius: 2px; transition: background-color 200ms ease; }
  .seg.aprovada { background: var(--pri); }
  .seg.espera { background: var(--amb-bg); box-shadow: inset 0 0 0 1px color-mix(in oklch, var(--amb-tx) 35%, transparent); }
  .seg.mudou { background: repeating-linear-gradient(135deg, var(--ink) 0 2px, var(--sel) 2px 5px); }
  .seg.nova { background: repeating-linear-gradient(90deg, var(--stripe) 0 2px, var(--mist) 2px 5px); }
  .legenda { margin: 0; font-size: 0.72rem; line-height: 1.5; }
</style>
