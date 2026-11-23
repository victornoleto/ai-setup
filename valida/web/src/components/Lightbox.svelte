<script lang="ts">
  // <dialog> modal nativo: foco preso pelo navegador e devolvido ao fechar (close() no cleanup).
  import Icon from "./Icon.svelte";
  import AntesDepois from "./Item/AntesDepois.svelte";
  import BlocoTexto from "./Item/BlocoTexto.svelte";
  import Miniatura from "./Item/Miniatura.svelte";
  import type { Evidencia } from "../lib/tipos";

  let { evidencias, indice, onmudar, onfechar }: {
    evidencias: Evidencia[]; indice: number; onmudar: (i: number) => void; onfechar: () => void;
  } = $props();
  let dlg: HTMLDialogElement;
  let modo = $state<"lado" | "deslizante">("lado");
  const ev = $derived(evidencias[indice]);
  const legenda = $derived(ev.legenda || `Evidência ${indice + 1}`);

  $effect(() => {
    const antes = document.activeElement as HTMLElement | null;
    dlg.showModal();
    return () => {
      dlg.close();
      antes?.focus?.();
    };
  });
</script>

<dialog bind:this={dlg} aria-label="Evidência {indice + 1} de {evidencias.length} · {legenda}"
  oncancel={(e) => { e.preventDefault(); onfechar(); }}>
  <div class="cab">
    <span class="tit">{legenda} <span class="quiet">· {indice + 1} de {evidencias.length}</span></span>
    {#if ev.tipo === "antes_depois"}
      <div class="modos" role="radiogroup" aria-label="Modo de comparação">
        <button class="btn sm" role="radio" aria-checked={modo === "lado"} class:on={modo === "lado"} onclick={() => (modo = "lado")}>Lado a lado</button>
        <button class="btn sm" role="radio" aria-checked={modo === "deslizante"} class:on={modo === "deslizante"} onclick={() => (modo = "deslizante")}>Deslizante</button>
      </div>
    {/if}
    <span class="esp"></span>
    <button class="btn ghost sm" onclick={onfechar} aria-label="Fechar (Esc)"><Icon name="x" size={15} /><span class="rot-fechar">Fechar <kbd>Esc</kbd></span></button>
  </div>
  <div class="corpo">
    <button class="btn nav" disabled={indice === 0} onclick={() => onmudar(indice - 1)} aria-label="Evidência anterior"><Icon name="esq" /></button>
    <div class="palco">
      {#if ev.tipo === "imagem"}
        <Miniatura src="/{ev.arquivo}" alt={legenda} />
      {:else if ev.tipo === "antes_depois"}
        <AntesDepois antes="/{ev.antes}" depois="/{ev.depois}" {legenda} {modo} />
      {:else if ev.tipo === "video"}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src="/{ev.arquivo}" controls></video>
      {:else if ev.tipo === "log" || ev.tipo === "diff"}
        <div class="texto"><BlocoTexto tipo={ev.tipo} arquivo={ev.arquivo} texto={ev.texto} cheio /></div>
      {/if}
    </div>
    <button class="btn nav" disabled={indice === evidencias.length - 1} onclick={() => onmudar(indice + 1)} aria-label="Próxima evidência"><Icon name="dir" /></button>
  </div>
  <p class="quiet dica"><kbd>←</kbd> <kbd>→</kbd> trocar · <kbd>Esc</kbd> fechar</p>
</dialog>

<style>
  dialog {
    width: 100vw; height: 100vh; max-width: none; max-height: none; margin: 0; padding: 0; border: 0;
    background: var(--page); color: var(--ink); display: flex; flex-direction: column;
  }
  dialog::backdrop { background: var(--page); }
  .cab { flex: none; display: flex; align-items: center; gap: 10px; padding: 8px 12px 8px 16px; border-bottom: 1px solid var(--line); background: var(--paper); flex-wrap: wrap; }
  .tit { font-weight: 600; font-size: 0.92rem; min-width: 0; overflow-wrap: anywhere; }
  .tit .quiet { font-weight: 400; }
  .esp { flex: 1; }
  .modos { display: inline-flex; gap: 4px; }
  .modos .on { background: var(--sel); border-color: var(--ink); }
  .corpo { flex: 1; min-height: 0; display: flex; align-items: center; gap: 8px; padding: 12px; }
  .palco { flex: 1; min-width: 0; height: 100%; display: flex; align-items: center; justify-content: center; }
  .palco :global(img), video { max-width: 100%; max-height: 100%; object-fit: contain; }
  .texto { width: 100%; height: 100%; border: 1px solid var(--line); border-radius: var(--r-card); overflow: hidden; }
  .nav { width: 40px; padding: 0; flex: none; }
  .dica { flex: none; margin: 0; padding: 6px 16px 10px; font-size: 0.74rem; text-align: center; }
  :global(.estreito) .rot-fechar, :global(.estreito) .dica { display: none; }
  :global(.estreito) .corpo { padding: 8px 4px; gap: 4px; }
  :global(.estreito) .nav { width: 32px; }
</style>
