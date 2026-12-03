<script lang="ts">
  // Barra flutuante sobre a seleção (Comentar C, Perguntar Q, Riscar D, Joinha L, rótulos rápidos), o popover de
  // texto e o aviso de seleção fora do bloco. Molde: AnnotationToolbar + CommentPopover do plannotator.
  import Icon from "../Icon.svelte";
  import { AVISO_BLOCO, anotador, ROTULOS_RAPIDOS } from "../../lib/anotador.svelte";

  let caixa = $state<HTMLElement>();
  let campo = $state<HTMLTextAreaElement>();
  let largura = $state(0);
  let altura = $state(0);
  const MARGEM = 12;
  // Tela estreita: a barra e o popover ficam presos embaixo, acima da faixa de anotações, sem cobrir a seleção.
  const mq = matchMedia("(max-width: 720px)");
  let preso = $state(mq.matches);
  mq.addEventListener("change", (e) => (preso = e.matches));

  const rect = $derived(anotador.pendente?.rect ?? anotador.aviso);
  const pos = $derived.by(() => {
    if (!rect) return { x: 0, y: 0 };
    const x = Math.min(Math.max(MARGEM, rect.x + rect.w / 2 - largura / 2), innerWidth - largura - MARGEM);
    const abaixo = rect.y + rect.h + 8;
    const y = abaixo + altura + MARGEM <= innerHeight ? abaixo : Math.max(MARGEM, rect.y - altura - 8);
    return { x, y };
  });

  const p = $derived(anotador.pendente);
  const sobre = $derived(
    !p ? "" : p.regiao ? "a região" : p.linhas ? (p.linhas.de === p.linhas.ate ? "a linha" : "as linhas") : p.trecho ? "o trecho" : p.arquivo ? "o arquivo" : "a seção",
  );
  const pergunta = $derived(anotador.editando === "pergunta");
  const rotulo = $derived(`${pergunta ? "Pergunta" : "Comentário"} sobre ${sobre}`);

  $effect(() => {
    if (anotador.editando) campo?.focus();
  });

  // Clique fora da barra (sem estar escrevendo) descarta a seleção pendente; o novo pointerup lê a próxima.
  function fora(ev: PointerEvent) {
    anotador.aviso = null;
    if (!anotador.pendente || anotador.editando) return;
    if (caixa?.contains(ev.target as Node)) return;
    if ((ev.target as Element)?.closest?.("[data-linha-diff], [data-regiao-camada]")) return;
    anotador.pendente = null;
  }
</script>

<svelte:document onpointerdown={fora} />

{#if p}
  <div class="flutua" class:preso bind:this={caixa} bind:clientWidth={largura} bind:clientHeight={altura}
    style:left={preso ? null : `${pos.x}px`} style:top={preso ? null : `${pos.y}px`} role={anotador.editando ? "dialog" : undefined} aria-label={anotador.editando ? "Nova anotação" : undefined}>
    {#if !anotador.editando}
      <div class="barra" role="toolbar" aria-label="Anotar a seleção">
        <button class="btn sm ghost" onclick={() => anotador.comentar("comentario")}><Icon name="comentario" size={14} />Comentar <kbd>C</kbd></button>
        <button class="btn sm ghost" onclick={() => anotador.comentar("pergunta")}><Icon name="pergunta" size={14} />Perguntar <kbd>Q</kbd></button>
        {#if anotador.pode("riscar")}
          <button class="btn sm ghost" onclick={() => anotador.criar("riscar")}><Icon name="riscar" size={14} />Riscar <kbd>D</kbd></button>
        {/if}
        {#if anotador.pode("joinha")}
          <button class="btn sm ghost" onclick={() => anotador.criar("joinha")}><Icon name="joinha" size={14} />Joinha <kbd>L</kbd></button>
        {/if}
        <span class="sep" aria-hidden="true"></span>
        {#each ROTULOS_RAPIDOS as r (r.rotulo)}
          <button class="btn sm ghost chip" onclick={() => anotador.criar(r.tipo, r.rotulo)}><Icon name="rotulo" size={13} />{r.rotulo}</button>
        {/each}
      </div>
    {:else}
      <div class="pop">
        {#if p.trecho}
          <blockquote class="clamp2">{p.trecho}</blockquote>
        {/if}
        <label class="vh" for="anot-texto">{rotulo}</label>
        <textarea id="anot-texto" bind:this={campo} rows="3" maxlength="20000"
          placeholder={pergunta ? "O que quero entender aqui" : "O que quero que mude aqui"} bind:value={anotador.rascunho}></textarea>
        <div class="linha">
          <button class="btn sm ghost" onclick={() => anotador.descartar()}>Cancelar <kbd>Esc</kbd></button>
          <button class="btn sm pri" disabled={!anotador.rascunho.trim()} onclick={() => anotador.criar(anotador.editando!, anotador.rascunho)}>
            <Icon name={pergunta ? "pergunta" : "comentario"} size={14} />{pergunta ? "Perguntar" : "Comentar"} <kbd>Ctrl+Enter</kbd></button>
        </div>
      </div>
    {/if}
  </div>
{:else if anotador.aviso}
  <div class="flutua aviso" class:preso bind:clientWidth={largura} bind:clientHeight={altura} role="status"
    style:left={preso ? null : `${pos.x}px`} style:top={preso ? null : `${pos.y}px`}>
    <Icon name="alerta" size={14} />{AVISO_BLOCO}
  </div>
{/if}

<style>
  .flutua { position: fixed; z-index: 40; max-width: calc(100vw - 24px); border-radius: var(--r-card); background: var(--paper); box-shadow: var(--float-shadow); animation: surgir 160ms cubic-bezier(0.2, 0.8, 0.2, 1); }
  @keyframes surgir { from { opacity: 0; transform: translateY(4px); } }
  .flutua.preso { left: 12px; right: 12px; bottom: calc(var(--faixa-h, 0px) + 12px); max-width: none; }
  .preso .pop { width: auto; }
  .preso .barra { justify-content: center; }
  .barra { display: flex; align-items: center; gap: 2px; padding: 4px; flex-wrap: wrap; }
  .sep { width: 1px; align-self: stretch; margin: 4px 4px; background: var(--line); }
  .chip { color: var(--quiet); }
  .chip:hover { color: var(--ink); }
  .pop { width: min(380px, calc(100vw - 24px)); padding: 10px; display: flex; flex-direction: column; gap: 8px; }
  blockquote { margin: 0; padding: 2px 0 2px 10px; border-left: 1px solid var(--pri); font-size: 0.82rem; line-height: 1.45; color: var(--quiet); overflow-wrap: anywhere; white-space: pre-wrap; }
  textarea { font-size: 0.875rem; }
  .linha { display: flex; justify-content: flex-end; gap: 6px; }
  .aviso { display: flex; align-items: center; gap: 8px; padding: 8px 12px; font-size: 0.8125rem; font-weight: 500; pointer-events: none; }
</style>
