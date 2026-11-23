<script lang="ts">
  import Miniatura from "./Miniatura.svelte";
  let { antes, depois, legenda = "", modo = "lado" }: { antes: string; depois: string; legenda?: string; modo?: "lado" | "deslizante" } = $props();
  let corte = $state(50);
</script>

{#if modo === "lado"}
  <span class="lado">
    <span class="par"><span class="rot quiet">Antes</span><Miniatura src={antes} alt="{legenda} — antes" /></span>
    <span class="par"><span class="rot quiet">Depois</span><Miniatura src={depois} alt="{legenda} — depois" /></span>
  </span>
{:else}
  <div class="desl">
    <div class="camadas">
      <img src={antes} alt="{legenda} — antes" />
      <img src={depois} alt="{legenda} — depois" style:clip-path="inset(0 0 0 {corte}%)" />
      <span class="divisor" style:left="{corte}%" aria-hidden="true"></span>
      <span class="marca esq" aria-hidden="true">Antes</span><span class="marca dir" aria-hidden="true">Depois</span>
    </div>
    <label class="quiet controle">Antes
      <input type="range" min="0" max="100" bind:value={corte} aria-label="Deslizar entre antes e depois" />
      Depois</label>
  </div>
{/if}

<style>
  .lado { display: flex; gap: 6px; width: 100%; height: 100%; }
  .par { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; align-items: center; justify-content: center; }
  .rot { font-size: 0.72rem; }
  .desl { display: flex; flex-direction: column; gap: 10px; height: 100%; width: 100%; }
  .camadas { position: relative; flex: 1; min-height: 0; }
  .camadas img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .divisor { position: absolute; top: 0; bottom: 0; width: 2px; background: var(--ink); }
  .controle { display: flex; align-items: center; gap: 10px; font-size: 0.82rem; justify-content: center; }
  input { width: min(360px, 60vw); accent-color: var(--ink); }
  .marca { position: absolute; top: 8px; font-size: 0.74rem; font-weight: 500; padding: 2px 8px; border-radius: var(--r-ctl); background: var(--paper); border: 1px solid var(--line); }
  .marca.esq { left: 8px; }
  .marca.dir { right: 8px; }
</style>
