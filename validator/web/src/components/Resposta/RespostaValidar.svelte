<script lang="ts">
  import Icon from "../Icon.svelte";
  import { textoDe, type Acoes } from "../../lib/acoes";
  import type { Estado } from "../../lib/estado.svelte";
  import type { ItemValidar } from "../../lib/tipos";

  let { estado, acoes, item, faixa = false }: { estado: Estado; acoes: Acoes; item: ItemValidar; faixa?: boolean } = $props();
  const texto = $derived(textoDe(estado, item.id));
  const MAX = 20000;
</script>

{#if faixa}
  <label for="mudanca-faixa" class="quiet rot-faixa">O que quero que mude</label>
  <textarea id="mudanca-faixa" data-campo rows="2" maxlength={MAX} placeholder="Deixe vazio se está tudo certo" value={texto}
    oninput={(e) => (estado.rascunhos[item.id] = e.currentTarget.value)}></textarea>
  <div class="linha">
    <button class="btn pri cresce" onclick={() => acoes.aprovar()} aria-label="Aprovar (A)"><Icon name="check" traco={2.5} />Aprovar</button>
    <button class="btn" disabled={!acoes.podePedirMudanca()} onclick={() => acoes.pedirMudanca()} aria-label="Pedir mudança (Ctrl+Enter)"><Icon name="lapis" size={15} />Mudança</button>
    <button class="btn ghost" onclick={() => acoes.pular()} aria-label="Pular por agora (P)"><Icon name="pular" /></button>
  </div>
{:else}
  <button class="btn pri lg cheio" onclick={() => acoes.aprovar()} aria-label="Aprovar (A)"><Icon name="check" traco={2.5} />Aprovar <kbd>A</kbd></button>
  <div class="quiet ou"><span></span>ou peça uma mudança<span></span></div>
  <label for="mudanca-lateral" class="rot">O que quero que mude <kbd>M</kbd></label>
  <textarea id="mudanca-lateral" data-campo rows="5" maxlength={MAX} placeholder="Ex.: a coluna CAGR precisa de largura mínima. Para um trecho, selecione-o no centro." value={texto}
    oninput={(e) => (estado.rascunhos[item.id] = e.currentTarget.value)}></textarea>
  {#if texto.length > MAX * 0.9}<span class="quiet cont">{texto.length}/{MAX}</span>{/if}
  <button class="btn cheio" disabled={!acoes.podePedirMudanca()} onclick={() => acoes.pedirMudanca()} aria-label="Pedir mudança (Ctrl+Enter)">
    <Icon name="lapis" size={15} />Pedir mudança <kbd>Ctrl+Enter</kbd></button>
{/if}

<style>
  .cheio { width: 100%; }
  .ou { display: flex; align-items: center; gap: 8px; font-size: 0.76rem; }
  .ou span { flex: 1; height: 1px; background: var(--line); }
  .rot { font-weight: 600; font-size: 0.86rem; display: flex; justify-content: space-between; }
  .rot-faixa { font-size: 0.8rem; }
  .cont { font-size: 0.74rem; align-self: flex-end; }
  .linha { display: flex; gap: 8px; }
  .cresce { flex: 1; }
</style>
