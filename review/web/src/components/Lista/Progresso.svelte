<script lang="ts">
  import type { Progresso } from "../../lib/estado.svelte";

  let { p }: { p: Progresso } = $props();
  const pct = (n: number) => (p.total ? `${(n / p.total) * 100}%` : "0");
  const esperam = $derived(p.faltando + p.porEstado.pulado);
</script>

<div class="prog">
  <div class="linha">
    <span><strong>{p.respondidos}</strong> de {p.total} respondidos</span>
    {#if esperam}<span class="amb">{esperam} faltando</span>{/if}
  </div>
  <div class="barra" aria-hidden="true">
    <div style:width={pct(p.porEstado.aprovado)} class="apr"></div>
    <div style:width={pct(p.porEstado.decidido)} class="dec"></div>
    <div style:width={pct(p.porEstado.mudanca)} class="mud"></div>
    <div style:width={pct(p.porEstado.pulado)} class="pul"></div>
    <div class="fal"></div>
  </div>
  <div class="quiet legenda">
    <span>{p.porEstado.aprovado} aprovados</span><span>{p.porEstado.decidido} decididos</span>
    <span>{p.porEstado.mudanca} com mudança</span><span>{p.porEstado.pulado} pulados</span>
  </div>
</div>

<style>
  .prog { display: flex; flex-direction: column; gap: 8px; padding: 14px 16px; border-bottom: 1px solid var(--line); }
  .linha { display: flex; justify-content: space-between; align-items: baseline; font-size: 0.8125rem; font-variant-numeric: tabular-nums; }
  strong { font-weight: 600; }
  .amb { color: var(--amb-tx); background: var(--amb-bg); padding: 0 6px; border-radius: var(--r-ctl); font-size: 0.78rem; font-weight: 500; }
  .barra { display: flex; height: 6px; border-radius: var(--r-ctl); overflow: hidden; gap: 2px; }
  .apr { background: var(--pri); }
  .dec { background: var(--quiet); }
  .mud { background: repeating-linear-gradient(135deg, var(--ink) 0 2px, var(--sel) 2px 5px); }
  .pul { background: repeating-linear-gradient(90deg, var(--stripe) 0 2px, var(--mist) 2px 5px); }
  .fal { flex: 1; background: var(--amb-bg); }
  .legenda { font-size: 0.72rem; line-height: 1.5; display: flex; flex-wrap: wrap; gap: 2px 10px; }
</style>
