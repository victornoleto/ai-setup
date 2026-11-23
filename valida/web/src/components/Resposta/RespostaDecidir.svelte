<script lang="ts">
  import Icon from "../Icon.svelte";
  import { escolhaDe, recomendada, textoDe, type Acoes } from "../../lib/acoes";
  import type { Estado } from "../../lib/estado.svelte";
  import type { ItemDecidir } from "../../lib/tipos";

  let { estado, acoes, item, faixa = false }: { estado: Estado; acoes: Acoes; item: ItemDecidir; faixa?: boolean } = $props();
  const escolha = $derived(item.opcoes.find((o) => o.id === escolhaDe(estado, item.id)));
  const rec = $derived(recomendada(item));
  const rotulo = $derived(acoes.rotuloDecidir());
</script>

{#if faixa}
  <div class="linha">
    <button class="btn pri cresce" disabled={!acoes.podeDecidir()} onclick={() => acoes.decidir()} aria-label="{rotulo} (A)"><Icon name="check" traco={2.5} />{rotulo}</button>
    <button class="btn ghost" onclick={() => acoes.pular()} aria-label="Pular por agora (P)"><Icon name="pular" size={15} />Pular</button>
  </div>
{:else}
  <div class="escolha">
    <span class="quiet peq">Sua escolha</span>
    <span class="valor">{escolha ? escolha.rotulo : textoDe(estado, item.id).trim() ? "Outra resposta (texto)" : "Nada escolhido"}</span>
    {#if rec}<span class="quiet peq">Recomendada: {item.opcoes.indexOf(rec) + 1}. {rec.rotulo}</span>{/if}
  </div>
  <label for="comentario-lateral" class="rot">Comentário ou outra resposta <kbd>M</kbd></label>
  <textarea id="comentario-lateral" data-campo rows="4" maxlength="20000" placeholder="Opcional. Escreva aqui se nenhuma opção serve."
    value={textoDe(estado, item.id)} oninput={(e) => (estado.rascunhos[item.id] = e.currentTarget.value)}></textarea>
  <button class="btn pri lg cheio" disabled={!acoes.podeDecidir()} onclick={() => acoes.decidir()} aria-label="{rotulo} (A)">
    <Icon name="check" traco={2.5} />{rotulo} <kbd>A</kbd></button>
{/if}

<style>
  .escolha { border: 1px solid var(--line); border-radius: var(--r-base); padding: 10px 12px; background: var(--page); display: flex; flex-direction: column; gap: 2px; }
  .peq { font-size: 0.76rem; }
  .valor { font-weight: 600; font-size: 0.95rem; line-height: 1.4; }
  .rot { font-weight: 600; font-size: 0.86rem; display: flex; justify-content: space-between; }
  .cheio { width: 100%; }
  .linha { display: flex; gap: 8px; }
  .cresce { flex: 1; }
</style>
