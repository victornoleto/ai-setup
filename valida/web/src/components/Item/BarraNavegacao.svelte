<script lang="ts">
  import Icon from "../Icon.svelte";
  let { onanterior, onproximo, tecladoAtivo }: { onanterior: () => void; onproximo: () => void; tecladoAtivo: boolean } = $props();
</script>

<div class="barra">
  <button class="btn sm pill" onclick={onanterior}><Icon name="esq" size={14} />Anterior <kbd>K</kbd></button>
  <button class="btn sm pill" onclick={onproximo}>Próximo <kbd>J</kbd><Icon name="dir" size={14} /></button>
  <span class="esp"></span>
  <span class="quiet dicas">
    <span><kbd>E</kbd> ampliar</span><span><kbd>R</kbd> resumo</span>
    <span class="teclado" class:pausado={!tecladoAtivo} aria-live="polite"><Icon name="teclado" size={13} />{tecladoAtivo ? "Teclado ativo" : "Teclado pausado"}</span>
  </span>
</div>

<style>
  .barra { flex: none; display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-top: 1px solid var(--line); background: var(--paper); }
  .pill { border-radius: 14px; }
  .esp { flex: 1; }
  .dicas { font-size: 0.74rem; display: inline-flex; gap: 12px; align-items: center; white-space: nowrap; }
  .teclado { display: inline-flex; gap: 5px; align-items: center; color: var(--ink); }
  .teclado.pausado { color: var(--quiet); }
</style>
