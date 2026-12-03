<script lang="ts">
  // Vale para a entrega inteira. O rascunho é do estado: o campo do Resumo mostra o mesmo texto.
  import type { Estado } from "../../lib/estado.svelte";

  let { estado, id = "comentario-geral" }: { estado: Estado; id?: string } = $props();
</script>

<section class="geral">
  <label for={id}>Comentário geral <span class="quiet">· opcional</span></label>
  <textarea {id} rows="3" maxlength="20000" placeholder="O que vale para a entrega inteira"
    value={estado.rascunhoGeral} oninput={(e) => (estado.rascunhoGeral = e.currentTarget.value)}
    onchange={(e) => estado.gravarGeral(e.currentTarget.value)}></textarea>
</section>

<style>
  .geral { display: flex; flex-direction: column; gap: 6px; }
  label { font-size: 0.8125rem; font-weight: 600; }
  label .quiet { font-weight: 400; font-size: 0.78rem; }
  textarea { font-size: 0.875rem; }
</style>
