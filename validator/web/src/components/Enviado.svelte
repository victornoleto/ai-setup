<script lang="ts">
  import Icon from "./Icon.svelte";
  let { respostas }: { respostas: number } = $props();
</script>

<div class="enviado">
  <div class="caixa">
    <span class="ok"><Icon name="check" size={24} traco={2.5} /></span>
    <h1>Respostas enviadas</h1>
    <p class="quiet">O agente já recebeu {respostas} {respostas === 1 ? "resposta" : "respostas"}. Pode fechar esta aba.</p>
  </div>
</div>

<style>
  .enviado { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; padding: 24px; background: var(--paper); }
  .caixa { max-width: 420px; display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center; }
  .ok { width: 48px; height: 48px; border-radius: 24px; background: var(--pri); color: var(--on-pri); display: flex; align-items: center; justify-content: center; }
  h1 { margin: 0; font-size: 1.45rem; font-weight: 600; }
  p { margin: 0; }
</style>
