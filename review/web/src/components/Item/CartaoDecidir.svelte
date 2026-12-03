<script lang="ts">
  import type { ItemDecidir } from "../../lib/tipos";

  let { item, escolha, onescolher }: { item: ItemDecidir; escolha: string | null; onescolher: (n: number) => void } = $props();
  const escolhida = $derived(item.opcoes.find((o) => o.id === escolha));
</script>

<div class="cartao">
  <div class="cab">
    <span class="quiet">Pergunta · escolha com <kbd>1</kbd>–<kbd>{item.opcoes.length}</kbd></span>
    <span class="quiet">{escolhida ? `Escolhida: ${escolhida.rotulo}` : "Nada escolhido"}</span>
  </div>
  <div role="radiogroup" aria-label="Opções" class="ops">
    {#each item.opcoes as o, i (o.id)}
      <button class="op" class:sel={o.id === escolha} role="radio" aria-checked={o.id === escolha ? "true" : "false"} onclick={() => onescolher(i + 1)}>
        <span class="bola" aria-hidden="true">{#if o.id === escolha}<span></span>{/if}</span>
        <span class="txt">
          <span class="rot">{i + 1}. {o.rotulo}{#if o.recomendada}<span class="rec">Recomendada</span>{/if}</span>
          {#if o.detalhe}<span class="quiet det">{o.detalhe}</span>{/if}
        </span>
        <kbd class="tecla">{i + 1}</kbd>
      </button>
    {/each}
  </div>
</div>

<style>
  .cartao { border-radius: var(--r-card); background: var(--page); box-shadow: var(--card-shadow); padding: 14px 14px 8px; display: flex; flex-direction: column; gap: 4px; }
  .cab { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-bottom: 4px; font-size: 0.76rem; flex-wrap: wrap; }
  .ops { display: flex; flex-direction: column; }
  .op {
    display: flex; align-items: flex-start; gap: 12px; padding: 10px; border-radius: var(--r-base); background: var(--paper);
    border: 1px solid var(--line); margin-bottom: 6px; cursor: pointer; text-align: left; width: 100%; font-family: inherit;
  }
  .op:hover { background: var(--mist); }
  .op.sel { background: var(--pri-soft); border-color: var(--pri); }
  .bola { width: 18px; height: 18px; margin-top: 3px; border-radius: 9px; border: 1.5px solid var(--ink); display: flex; align-items: center; justify-content: center; flex: none; }
  .bola span { width: 8px; height: 8px; border-radius: 4px; background: var(--pri); }
  .op.sel .bola { border-color: var(--pri); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .rot { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-weight: 500; font-size: 0.98rem; line-height: 1.45; }
  .rec { display: inline-flex; align-items: center; height: 20px; padding: 0 7px; border-radius: var(--r-ctl); font-size: 0.74rem; font-weight: 500; border: 1px solid var(--ink); }
  .det { font-size: 0.86rem; line-height: 1.45; }
  .tecla { margin-top: 3px; }
  :global(.estreito) .tecla { display: none; }
</style>
