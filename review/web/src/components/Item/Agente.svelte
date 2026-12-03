<script lang="ts">
  import Icon from "../Icon.svelte";
  import { anotavel } from "../../lib/anotador.svelte";
  let { conferido = [], naoVerificado = [] }: { conferido?: string[]; naoVerificado?: string[] } = $props();
</script>

{#if conferido.length || naoVerificado.length}
  <div class="agente" use:anotavel={"agente"}>
    {#if conferido.length}
      <div class="caixa">
        <h2>O agente conferiu</h2>
        <ul>{#each conferido as x, i (i)}<li><Icon name="check" size={14} traco={2.5} /><span>{x}</span></li>{/each}</ul>
      </div>
    {/if}
    {#if naoVerificado.length}
      <div class="caixa nao">
        <h2>Não verificou</h2>
        <ul>{#each naoVerificado as x, i (i)}<li class="quiet-ic"><Icon name="tracejado" size={14} /><span>{x}</span></li>{/each}</ul>
      </div>
    {/if}
  </div>
{/if}

<style>
  .agente { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 260px), 1fr)); gap: 12px; }
  .caixa { border: 1px solid transparent; border-radius: var(--r-card); padding: 12px 14px; background: var(--paper); box-shadow: var(--card-shadow); }
  .caixa.nao { border-style: dashed; border-color: var(--quiet); background: transparent; box-shadow: none; }
  h2 { margin: 0 0 6px; font-size: 0.8125rem; font-weight: 600; }
  ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 4px; font-size: 0.875rem; line-height: 1.45; }
  li { display: flex; gap: 8px; align-items: flex-start; }
  li :global(svg) { margin-top: 3px; }
  .quiet-ic :global(svg) { color: var(--quiet); }
</style>
