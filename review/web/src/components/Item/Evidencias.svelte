<script lang="ts">
  import Icon from "../Icon.svelte";
  import Miniatura from "./Miniatura.svelte";
  import AntesDepois from "./AntesDepois.svelte";
  import BlocoTexto from "./BlocoTexto.svelte";
  import Diff from "./Diff.svelte";
  import { anotavel } from "../../lib/anotador.svelte";
  import type { Evidencia } from "../../lib/tipos";

  let { evidencias, onabrir, estreito = false }: { evidencias: Evidencia[]; onabrir: (i: number) => void; estreito?: boolean } = $props();
  const visuais = $derived(evidencias.map((ev, i) => ({ ev, i })).filter(({ ev }) => ev.tipo !== "log" && ev.tipo !== "diff"));
  const textos = $derived(evidencias.map((ev, i) => ({ ev, i })).filter(({ ev }) => ev.tipo === "log" || ev.tipo === "diff"));
  const TIPO = { imagem: "imagem", antes_depois: "antes × depois", video: "vídeo", log: "log", diff: "diff" };
  const legenda = (ev: Evidencia, i: number) => ev.legenda || `Evidência ${i + 1}`;
</script>

<section class="evs">
  <div class="cab">
    <h2>Evidências <span class="quiet">· {evidencias.length}</span></h2>
    {#if !estreito}<span class="quiet dica"><kbd>E</kbd> ampliar</span>{/if}
  </div>
  {#if visuais.length}
    <div class="grade">
      {#each visuais as { ev, i } (i)}
        <div class="cartao">
          <!-- Clique na imagem amplia (mouse); pelo teclado, o botão do rodapé faz o mesmo. Vídeo fica com os controles. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <span class="area" class:ampliavel={ev.tipo !== "video"} onclick={() => ev.tipo !== "video" && onabrir(i)}>
            {#if ev.tipo === "imagem"}
              <Miniatura src="/{ev.arquivo}" alt={legenda(ev, i)} />
            {:else if ev.tipo === "antes_depois"}
              <AntesDepois antes="/{ev.antes}" depois="/{ev.depois}" legenda={legenda(ev, i)} />
            {:else if ev.tipo === "video"}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video src="/{ev.arquivo}" controls preload="metadata"></video>
            {/if}
          </span>
          <button class="rodape" onclick={() => onabrir(i)} aria-label="Ampliar evidência: {legenda(ev, i)}">
            <span>{legenda(ev, i)}</span>
            <span class="quiet tipo">{TIPO[ev.tipo]} <Icon name="ampliar" size={13} /></span>
          </button>
        </div>
      {/each}
    </div>
  {/if}
  {#each textos as { ev, i } (i)}
    {#if ev.tipo === "log" || ev.tipo === "diff"}
      <div class="texto">
        <div class="tcab">
          <span class="mono">{legenda(ev, i)} <span class="quiet">· {TIPO[ev.tipo]}</span></span>
          <button class="btn ghost sm" onclick={() => onabrir(i)} aria-label="Ampliar evidência: {legenda(ev, i)}"><Icon name="ampliar" size={13} />Ampliar</button>
        </div>
        {#if ev.tipo === "diff" && ev.arquivos_diff?.length}
          <Diff arquivos={ev.arquivos_diff} indice={i} />
        {:else}
          <div use:anotavel={`evidencia:${i}`}><BlocoTexto tipo={ev.tipo} arquivo={ev.arquivo} texto={ev.texto} /></div>
        {/if}
      </div>
    {/if}
  {/each}
</section>

<style>
  .evs { display: flex; flex-direction: column; gap: 10px; }
  .cab { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; }
  h2 { margin: 0; font-size: 0.875rem; font-weight: 600; }
  h2 .quiet { font-weight: 400; font-size: 0.82rem; }
  .dica { font-size: 0.78rem; }
  .grade { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 230px), 1fr)); gap: 12px; }
  .cartao { display: flex; flex-direction: column; border-radius: var(--r-card); background: var(--paper); overflow: hidden; box-shadow: var(--card-shadow); transition: box-shadow 160ms ease; }
  .cartao:hover { box-shadow: var(--float-shadow); }
  .area.ampliavel { cursor: zoom-in; }
  .area { display: flex; justify-content: center; align-items: center; aspect-ratio: 16 / 10; padding: 10px; background: var(--mist); }
  video { max-width: 100%; max-height: 100%; }
  .rodape {
    display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 8px 12px; font-size: 0.8125rem;
    line-height: 1.3; width: 100%; border: 0; border-top: 1px solid var(--line); background: var(--paper); cursor: pointer; text-align: left;
  }
  .rodape:hover { background: var(--mist); }
  .tipo { display: inline-flex; align-items: center; gap: 5px; white-space: nowrap; }
  .texto { border-radius: var(--r-card); overflow: hidden; background: var(--paper); box-shadow: var(--card-shadow); }
  .tcab { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 6px 8px 6px 12px; border-bottom: 1px solid var(--line); font-size: 0.82rem; }
  .mono { font-family: var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
