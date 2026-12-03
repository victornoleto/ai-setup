<script lang="ts">
  // Uma evidência do documento: imagem, antes × depois, vídeo, log ou diff. Ampliar abre a galeria no palco.
  import Icon from "../Icon.svelte";
  import Miniatura from "./Miniatura.svelte";
  import AntesDepois from "./AntesDepois.svelte";
  import BlocoTexto from "./BlocoTexto.svelte";
  import Diff from "./Diff.svelte";
  import { alvoDe, anotavel } from "../../lib/anotador.svelte";
  import { TIPO_EVIDENCIA, legendaDe, type BlocoEvidencia } from "../../lib/galeria";

  let { bloco, secao, indice, onabrir }: { bloco: BlocoEvidencia; secao: string; indice: number; onabrir: () => void } = $props();
  const legenda = $derived(legendaDe(bloco));
</script>

{#if bloco.tipo === "log" || bloco.tipo === "diff"}
  <figure class="ev texto" data-evidencia={indice}>
    <figcaption>
      <span class="nome">{legenda}{#if bloco.legenda}{" "}<span class="quiet">· {TIPO_EVIDENCIA[bloco.tipo]}</span>{/if}</span>
      <button class="btn ghost sm" onclick={onabrir} aria-label="Ampliar: {legenda}"><Icon name="ampliar" size={13} />Ampliar</button>
    </figcaption>
    {#if bloco.tipo === "diff" && bloco.arquivos_diff.length}
      <Diff arquivos={bloco.arquivos_diff} {secao} bloco={indice} />
    {:else}
      <div use:anotavel={alvoDe(secao, indice)}><BlocoTexto tipo={bloco.tipo} arquivo={bloco.arquivo} texto={bloco.tipo === "diff" ? bloco.texto : undefined} /></div>
    {/if}
  </figure>
{:else}
  <figure class="ev visual" class:largo={bloco.tipo === "antes_depois"} data-evidencia={indice}>
    <!-- Clique na imagem amplia (mouse); pelo teclado, o botão da legenda faz o mesmo. Vídeo fica com os controles. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="area" class:ampliavel={bloco.tipo !== "video"} onclick={() => bloco.tipo !== "video" && onabrir()}>
      {#if bloco.tipo === "imagem"}
        <Miniatura src="/{bloco.arquivo}" alt={legenda} />
      {:else if bloco.tipo === "antes_depois"}
        <AntesDepois antes="/{bloco.antes}" depois="/{bloco.depois}" {legenda} />
      {:else}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src="/{bloco.arquivo}" controls preload="metadata"></video>
      {/if}
    </div>
    <figcaption>
      <span class="nome">{legenda}</span>
      <button class="btn ghost sm" onclick={onabrir} aria-label="Ampliar: {legenda}">
        <span class="quiet">{TIPO_EVIDENCIA[bloco.tipo]}</span><Icon name="ampliar" size={13} /></button>
    </figcaption>
  </figure>
{/if}

<style>
  .ev { margin: 0; border-radius: var(--r-card); background: var(--paper); box-shadow: var(--card-shadow); overflow: hidden; min-width: 0; }
  .visual { display: flex; flex-direction: column; transition: box-shadow 180ms ease; }
  .visual:hover { box-shadow: var(--float-shadow); }
  /* Altura fixa: a imagem que chega depois não empurra o texto que você está lendo. */
  .area { display: flex; justify-content: center; align-items: center; height: clamp(180px, 34vh, 340px); padding: 12px; background: var(--mist); }
  .area.ampliavel { cursor: zoom-in; }
  video { max-width: 100%; max-height: 100%; }
  figcaption { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 4px 6px 4px 12px; font-size: 0.8125rem; line-height: 1.3; }
  .visual figcaption { border-top: 1px solid var(--line); }
  .texto figcaption { border-bottom: 1px solid var(--line); }
  .texto .nome { font-family: var(--mono); font-size: 0.78rem; }
  .nome { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  figcaption .btn { flex: none; }
</style>
