<script lang="ts">
  // Barra flutuante sobre a seleção (Comentar C, Riscar D, rótulos rápidos) e o popover de comentário.
  // Molde: AnnotationToolbar + CommentPopover do plannotator.
  import Icon from "../Icon.svelte";
  import { anotador, ROTULOS_RAPIDOS } from "../../lib/anotador.svelte";

  let caixa = $state<HTMLElement>();
  let campo = $state<HTMLTextAreaElement>();
  let largura = $state(0);
  let altura = $state(0);
  const MARGEM = 12;
  // Tela estreita: a barra e o popover ficam presos embaixo, acima da faixa de resposta, sem cobrir a seleção.
  const mq = matchMedia("(max-width: 720px)");
  let preso = $state(mq.matches);
  mq.addEventListener("change", (e) => (preso = e.matches));

  const pos = $derived.by(() => {
    const p = anotador.pendente;
    if (!p) return { x: 0, y: 0 };
    const vw = innerWidth;
    const vh = innerHeight;
    const x = Math.min(Math.max(MARGEM, p.rect.x + p.rect.w / 2 - largura / 2), vw - largura - MARGEM);
    const abaixo = p.rect.y + p.rect.h + 8;
    const y = abaixo + altura + MARGEM <= vh ? abaixo : Math.max(MARGEM, p.rect.y - altura - 8);
    return { x, y };
  });

  $effect(() => {
    if (anotador.editando) campo?.focus();
  });

  // Clique fora da barra (sem estar escrevendo) descarta a seleção pendente; o novo pointerup lê a próxima.
  function fora(ev: PointerEvent) {
    if (!anotador.pendente || anotador.editando) return;
    if (caixa?.contains(ev.target as Node)) return;
    if ((ev.target as Element)?.closest?.("[data-linha-diff], [data-regiao-camada]")) return;
    anotador.pendente = null;
  }
</script>

<svelte:document onpointerdown={fora} />

{#if anotador.pendente}
  <div class="flutua" class:preso bind:this={caixa} bind:clientWidth={largura} bind:clientHeight={altura}
    style:left={preso ? null : `${pos.x}px`} style:top={preso ? null : `${pos.y}px`} role="dialog" aria-label={anotador.editando ? "Comentar o trecho" : "Anotar a seleção"}>
    {#if !anotador.editando}
      <div class="barra" role="toolbar" aria-label="Anotar a seleção">
        <button class="btn sm ghost" onclick={() => anotador.comentar()}><Icon name="comentario" size={14} />Comentar <kbd>C</kbd></button>
        <button class="btn sm ghost" onclick={() => anotador.criar("riscar")}><Icon name="riscar" size={14} />Riscar <kbd>D</kbd></button>
        <span class="sep" aria-hidden="true"></span>
        {#each ROTULOS_RAPIDOS as r (r)}
          <button class="btn sm ghost chip" onclick={() => anotador.criar("comentario", r)}><Icon name="rotulo" size={13} />{r}</button>
        {/each}
      </div>
    {:else}
      <div class="pop">
        {#if anotador.pendente.trecho}
          <blockquote class="clamp2">{anotador.pendente.trecho}</blockquote>
        {/if}
        <label class="vh" for="anot-texto">Comentário sobre o trecho</label>
        <textarea id="anot-texto" bind:this={campo} rows="3" maxlength="20000" placeholder="O que quero que mude aqui"
          bind:value={anotador.rascunho}></textarea>
        <div class="linha">
          <button class="btn sm ghost" onclick={() => anotador.descartar()}>Cancelar <kbd>Esc</kbd></button>
          <button class="btn sm pri" disabled={!anotador.rascunho.trim()} onclick={() => anotador.criar("comentario", anotador.rascunho)}>
            <Icon name="comentario" size={14} />Comentar <kbd>Ctrl+Enter</kbd></button>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .flutua { position: fixed; z-index: 40; max-width: calc(100vw - 24px); border-radius: var(--r-card); background: var(--paper); box-shadow: var(--float-shadow); }
  .flutua.preso { left: 12px; right: 12px; bottom: calc(var(--faixa-h, 0px) + 12px); max-width: none; }
  .preso .pop { width: auto; }
  .preso .barra { justify-content: center; }
  .barra { display: flex; align-items: center; gap: 2px; padding: 4px; flex-wrap: wrap; }
  .sep { width: 1px; align-self: stretch; margin: 4px 4px; background: var(--line); }
  .chip { color: var(--quiet); }
  .chip:hover { color: var(--ink); }
  .pop { width: min(360px, calc(100vw - 24px)); padding: 10px; display: flex; flex-direction: column; gap: 8px; }
  blockquote { margin: 0; padding: 2px 0 2px 10px; border-left: 3px solid var(--pri); font-size: 0.82rem; line-height: 1.45; color: var(--quiet); overflow-wrap: anywhere; white-space: pre-wrap; }
  textarea { font-size: 0.875rem; }
  .linha { display: flex; justify-content: flex-end; gap: 6px; }
</style>
