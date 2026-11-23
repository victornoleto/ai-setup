<script lang="ts">
  import type { Grupo } from "../../lib/tipos";
  let { grupo }: { grupo: Grupo | undefined } = $props();
</script>

{#if grupo}
  <div class="ctx"><span class="nome">{grupo.nome}</span>{#if grupo.contexto}<span class="quiet">{" "}· {grupo.contexto}</span>{/if}</div>
{/if}

<style>
  .ctx { font-size: 0.84rem; line-height: 1.5; padding: 8px 12px; background: var(--page); border: 1px solid var(--line); border-radius: var(--r-base); }
  .nome { font-weight: 600; }
</style>
