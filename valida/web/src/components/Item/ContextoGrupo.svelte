<script lang="ts">
  import type { Grupo } from "../../lib/tipos";
  let { grupo }: { grupo: Grupo | undefined } = $props();
</script>

{#if grupo}
  <div class="ctx"><span class="nome">{grupo.nome}</span>{#if grupo.contexto}<span class="quiet">{" "}· {grupo.contexto}</span>{/if}</div>
{/if}

<style>
  .ctx { font-size: 0.8125rem; line-height: 1.5; padding: 9px 14px; background: var(--page); border-radius: var(--r-card); box-shadow: var(--card-shadow); }
  .nome { font-weight: 600; }
</style>
