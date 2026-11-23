<script lang="ts">
  let { nome, feitos, total }: { nome: string; feitos: number; total: number } = $props();
</script>

<div class="faixa"><span class="nome">{nome}</span><span class="quiet">{feitos} de {total}</span></div>

<style>
  .faixa {
    display: flex; justify-content: space-between; align-items: baseline; gap: 8px; padding: 6px 12px;
    background: var(--mist); border-top: 1px solid var(--line); border-bottom: 1px solid var(--line);
    font-size: 0.8rem; line-height: 1.4;
  }
  .nome { font-weight: 600; }
</style>
