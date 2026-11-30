<script lang="ts">
  // Conteúdo dos slides HTML da galeria: antes × depois (com Lado a lado / Deslizante) e log/diff inteiros.
  import AntesDepois from "./Item/AntesDepois.svelte";
  import BlocoTexto from "./Item/BlocoTexto.svelte";
  import Diff from "./Item/Diff.svelte";
  import { anotavel } from "../lib/anotador.svelte";
  import type { Evidencia } from "../lib/tipos";

  let { ev, legenda, indice }: { ev: Evidencia; legenda: string; indice: number } = $props();
  let modo = $state<"lado" | "deslizante">("lado");
</script>

<div class="slide" data-selectable>
  {#if ev.tipo === "antes_depois"}
    <div class="modos" role="radiogroup" aria-label="Modo de comparação">
      <button class="btn sm" role="radio" aria-checked={modo === "lado"} class:on={modo === "lado"} onclick={() => (modo = "lado")}>Lado a lado</button>
      <button class="btn sm" role="radio" aria-checked={modo === "deslizante"} class:on={modo === "deslizante"} onclick={() => (modo = "deslizante")}>Deslizante</button>
    </div>
    <div class="palco"><AntesDepois antes="/{ev.antes}" depois="/{ev.depois}" {legenda} {modo} /></div>
  {:else if ev.tipo === "diff" && ev.arquivos_diff?.length}
    <div class="texto"><Diff arquivos={ev.arquivos_diff} {indice} cheio /></div>
  {:else if ev.tipo === "log" || ev.tipo === "diff"}
    <div class="texto" use:anotavel={`evidencia:${indice}`}><BlocoTexto tipo={ev.tipo} arquivo={ev.arquivo} texto={ev.texto} cheio /></div>
  {/if}
</div>

<style>
  .slide { width: 100%; height: 100%; display: flex; flex-direction: column; gap: 10px; color: var(--ink); font-family: var(--sans); }
  .modos { flex: none; display: inline-flex; gap: 2px; align-self: center; padding: 3px; border-radius: var(--r-card); background: var(--paper); box-shadow: var(--card-shadow); }
  .modos .btn { border-color: transparent; background: transparent; }
  .modos .on { background: var(--pri-soft); color: var(--ink); font-weight: 600; }
  .palco { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; }
  .palco :global(img) { max-width: 100%; max-height: 100%; object-fit: contain; }
  .texto { flex: 1; min-height: 0; border-radius: var(--r-card); overflow: hidden; background: var(--paper); box-shadow: var(--card-shadow); }
</style>
