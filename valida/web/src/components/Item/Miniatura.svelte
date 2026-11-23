<script lang="ts">
  import Icon from "../Icon.svelte";
  let { src, alt }: { src: string; alt: string } = $props();
  let falhou = $state(false);
  $effect(() => {
    src;
    falhou = false;
  });
</script>

{#if falhou}
  <span class="falta"><Icon name="alerta" size={15} />Arquivo não encontrado</span>
{:else}
  <img {src} {alt} loading="lazy" onerror={() => (falhou = true)} />
{/if}

<style>
  img { max-width: 100%; max-height: 100%; object-fit: contain; display: block; border-radius: var(--r-ctl); }
  .falta { display: inline-flex; align-items: center; gap: 6px; font-size: 0.82rem; color: var(--quiet); border: 1px dashed var(--quiet); border-radius: var(--r-ctl); padding: 6px 10px; align-self: center; }
</style>
