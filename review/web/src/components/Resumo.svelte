<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Estado } from "../lib/estado.svelte";

  let { estado }: { estado: Estado } = $props();
  const p = $derived(estado.progresso);
</script>

<div class="rolagem">
  <section class="resumo" aria-labelledby="resumo-titulo">
    <h1 id="resumo-titulo">Resumo</h1>
    <p class="quiet">{p.aprovadas} de {p.total} seções aprovadas.</p>
    <div class="botoes">
      <button class="btn pri" disabled={estado.enviando} onclick={() => estado.enviar()}><Icon name="enviar" size={15} />Enviar <kbd>Ctrl+Enter</kbd></button>
      <button class="btn ghost" onclick={() => estado.voltar()}>Voltar <kbd>Esc</kbd></button>
    </div>
  </section>
</div>

<style>
  .rolagem { flex: 1; min-height: 0; overflow: auto; padding: 28px 32px; }
  .resumo { max-width: 680px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }
  h1 { margin: 0; font-size: 1.375rem; font-weight: 700; line-height: 1.3; letter-spacing: -0.025em; }
  p { margin: 0; }
  .botoes { display: flex; gap: 8px; flex-wrap: wrap; }
</style>
