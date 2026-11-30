<script lang="ts">
  import Icon from "../Icon.svelte";
  let { onanterior, onproximo, tecladoAtivo }: { onanterior: () => void; onproximo: () => void; tecladoAtivo: boolean } = $props();
</script>

<div class="barra">
  <div class="grupo" role="group" aria-label="Navegar entre itens">
    <button class="btn sm ghost" onclick={onanterior}><Icon name="esq" size={14} />Anterior <kbd>K</kbd></button>
    <span class="sep" aria-hidden="true"></span>
    <button class="btn sm ghost" onclick={onproximo}>Próximo <kbd>J</kbd><Icon name="dir" size={14} /></button>
  </div>
  <span class="esp"></span>
  <span class="quiet dicas">
    <span><kbd>E</kbd> ampliar</span><span><kbd>R</kbd> resumo</span>
    <span class="teclado" class:pausado={!tecladoAtivo} aria-live="polite"><Icon name="teclado" size={13} />{tecladoAtivo ? "Teclado ativo" : "Teclado pausado"}</span>
  </span>
</div>

<style>
  .barra { flex: none; display: flex; align-items: center; gap: 8px; padding: 8px 14px; border-top: 1px solid var(--line); background: var(--page); }
  .grupo { display: inline-flex; align-items: center; gap: 2px; padding: 3px; border-radius: var(--r-card); background: var(--paper); box-shadow: var(--card-shadow); }
  .sep { width: 1px; height: 16px; background: var(--line); }
  .esp { flex: 1; }
  .dicas { font-size: 0.72rem; display: inline-flex; gap: 12px; align-items: center; white-space: nowrap; }
  .teclado { display: inline-flex; gap: 5px; align-items: center; color: var(--ink); }
  .teclado.pausado { color: var(--quiet); }
</style>
