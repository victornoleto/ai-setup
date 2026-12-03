<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Estado } from "../lib/estado.svelte";

  let { estado: _estado }: { estado: Estado } = $props();
</script>

<div class="enviado">
  <div class="caixa">
    <span class="ok"><Icon name="check" size={24} traco={2.5} /></span>
    <h1>Enviado</h1>
    <p class="quiet">Esperando a versão nova.</p>
  </div>
</div>

<style>
  .enviado { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; padding: 24px; background: var(--paper); }
  .caixa { max-width: 420px; display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center; }
  .ok { width: 48px; height: 48px; border-radius: 24px; background: var(--pri); color: var(--on-pri); display: flex; align-items: center; justify-content: center; }
  h1 { margin: 0; font-size: 1.375rem; font-weight: 700; letter-spacing: -0.025em; }
  p { margin: 0; }
</style>
