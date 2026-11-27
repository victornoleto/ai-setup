<script lang="ts">
  let { nome, feitos, total }: { nome: string; feitos: number; total: number } = $props();
</script>

<div class="faixa"><span class="nome">{nome}</span><span class="quiet">{feitos} de {total}</span></div>

<style>
  .faixa {
    display: flex; justify-content: space-between; align-items: baseline; gap: 8px; padding: 16px 16px 4px;
    font-size: 0.75rem; line-height: 1.4; font-variant-numeric: tabular-nums;
  }
  .nome { font-weight: 600; }
</style>
