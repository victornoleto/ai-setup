<script lang="ts">
  // Os blocos de uma seção, na ordem. Evidências visuais seguidas (imagem, antes × depois, vídeo) ficam lado a lado.
  import Bloco from "./Bloco.svelte";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Bloco as TBloco } from "../../lib/tipos";

  let { blocos, secao, estado, onAbrirEvidencia }: {
    blocos: TBloco[]; secao: string; estado: Estado; onAbrirEvidencia: (secao: string, bloco: number) => void;
  } = $props();

  const visual = (b: TBloco) => b.tipo === "imagem" || b.tipo === "antes_depois" || b.tipo === "video";
  type Item = { b: TBloco; i: number };
  const grupos = $derived(
    blocos.reduce<Item[][]>((acc, b, i) => {
      const ultimo = acc.at(-1);
      if (ultimo && visual(b) && visual(ultimo[0].b)) ultimo.push({ b, i });
      else acc.push([{ b, i }]);
      return acc;
    }, []),
  );
</script>

{#each grupos as g (g[0].i)}
  {#if g.length > 1}
    <div class="grade">
      {#each g as { b, i } (i)}<Bloco bloco={b} indice={i} {secao} {estado} {onAbrirEvidencia} />{/each}
    </div>
  {:else}
    <Bloco bloco={g[0].b} indice={g[0].i} {secao} {estado} {onAbrirEvidencia} />
  {/if}
{/each}

<style>
  .grade { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 260px), 1fr)); gap: 12px; }
  .grade :global(.largo) { grid-column: span 2; }
  @media (max-width: 720px) { .grade :global(.largo) { grid-column: auto; } }
</style>
