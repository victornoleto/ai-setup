<script lang="ts">
  // Conteúdo dos slides HTML da galeria: antes × depois (com Lado a lado / Deslizante) e log/diff inteiros.
  import AntesDepois from "./Documento/AntesDepois.svelte";
  import BlocoTexto from "./Documento/BlocoTexto.svelte";
  import Diff from "./Documento/Diff.svelte";
  import { alvoDe, anotavel } from "../lib/anotador.svelte";
  import type { BlocoEvidencia } from "../lib/galeria";

  let { bloco, legenda, secao, indice }: { bloco: BlocoEvidencia; legenda: string; secao: string; indice: number } = $props();
  let modo = $state<"lado" | "deslizante">("lado");
</script>

<div class="slide" data-selectable>
  {#if bloco.tipo === "antes_depois"}
    <div class="modos" role="radiogroup" aria-label="Modo de comparação">
      <button class="btn sm" role="radio" aria-checked={modo === "lado"} class:on={modo === "lado"} onclick={() => (modo = "lado")}>Lado a lado</button>
      <button class="btn sm" role="radio" aria-checked={modo === "deslizante"} class:on={modo === "deslizante"} onclick={() => (modo = "deslizante")}>Deslizante</button>
    </div>
    <div class="palco"><AntesDepois antes="/{bloco.antes}" depois="/{bloco.depois}" {legenda} {modo} /></div>
  {:else if bloco.tipo === "diff" && bloco.arquivos_diff.length}
    <div class="texto"><Diff arquivos={bloco.arquivos_diff} {secao} bloco={indice} cheio /></div>
  {:else if bloco.tipo === "log" || bloco.tipo === "diff"}
    <div class="texto" use:anotavel={alvoDe(secao, indice)}>
      <BlocoTexto tipo={bloco.tipo} arquivo={bloco.arquivo} texto={bloco.tipo === "diff" ? bloco.texto : undefined} cheio /></div>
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
