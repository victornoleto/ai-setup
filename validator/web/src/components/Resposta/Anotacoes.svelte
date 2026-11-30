<script lang="ts">
  // Anotações do item atual em cartões (molde: AnnotationPanel do plannotator). Clique leva ao trecho.
  import Icon from "../Icon.svelte";
  import { anotador, descreverAlvo } from "../../lib/anotador.svelte";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Item } from "../../lib/tipos";

  let { estado, item }: { estado: Estado; item: Item } = $props();
  const lista = $derived(estado.anotacoesDe(item.id));
  let editando = $state<string | null>(null);
  let texto = $state("");

  function editar(id: string, atual = "") {
    editando = id;
    texto = atual;
  }
  async function salvar(id: string) {
    if (await estado.editarAnotacao(item.id, id, texto.trim())) editando = null;
  }
</script>

<section class="anots" aria-labelledby="anots-titulo">
  <div class="cab"><span class="forte" id="anots-titulo">Anotações</span><span class="quiet">{lista.length}</span></div>
  {#if !lista.length}
    <p class="quiet vazio">Selecione um trecho do texto, clique no número de uma linha do diff ou marque uma região
      numa imagem (<kbd>G</kbd> na galeria) para comentar exatamente ali.</p>
  {/if}
  <ol>
    {#each lista as an, n (an.id)}
      <li class="cartao" class:ativa={anotador.ativa === an.id} data-anotacao={an.id}>
        <button class="topo" onclick={() => anotador.focar(an.id)} onmouseenter={() => (anotador.ativa = an.id)}
          onmouseleave={() => anotador.ativa === an.id && (anotador.ativa = null)}>
          <span class="num">{n + 1}</span>
          <Icon name={an.tipo === "riscar" ? "riscar" : an.regiao ? "regiao" : "comentario"} size={13} />
          <span class="onde">{an.tipo === "riscar" ? "Riscar · " : ""}{descreverAlvo(item, an)}</span>
        </button>
        {#if an.trecho}<blockquote class:riscado={an.tipo === "riscar"}>{an.trecho}</blockquote>{/if}
        {#if editando === an.id}
          <label class="vh" for="edit-{an.id}">Editar comentário</label>
          <!-- svelte-ignore a11y_autofocus -->
          <textarea id="edit-{an.id}" rows="3" bind:value={texto} autofocus
            onkeydown={(e) => {
              if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); e.stopPropagation(); salvar(an.id); }
              if (e.key === "Escape") { e.stopPropagation(); editando = null; }
            }}></textarea>
          <div class="acoes">
            <button class="btn sm ghost" onclick={() => (editando = null)}>Cancelar</button>
            <button class="btn sm pri" disabled={an.tipo === "comentario" && !texto.trim()} onclick={() => salvar(an.id)}>Salvar</button>
          </div>
        {:else}
          {#if an.texto}<p class="texto">{an.texto}</p>{/if}
          <div class="acoes">
            <button class="btn sm ghost" onclick={() => editar(an.id, an.texto)} aria-label="Editar anotação {n + 1}">Editar</button>
            <button class="btn sm ghost" onclick={() => estado.removerAnotacao(item.id, an.id)} aria-label="Remover anotação {n + 1}">
              <Icon name="lixeira" size={13} />Remover</button>
          </div>
        {/if}
      </li>
    {/each}
  </ol>
</section>

<style>
  .anots { padding: 12px 14px 14px; border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 8px; }
  .cab { display: flex; justify-content: space-between; font-size: 0.78rem; }
  .forte { font-weight: 600; }
  .vazio { margin: 0; font-size: 0.8rem; line-height: 1.5; }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .cartao { border-radius: var(--r-card); background: var(--paper); box-shadow: var(--card-shadow); padding: 8px 10px; display: flex; flex-direction: column; gap: 6px; transition: box-shadow 160ms ease; }
  .cartao.ativa { box-shadow: 0 0 0 2px var(--pri), var(--card-shadow); }
  .topo { all: unset; display: flex; align-items: center; gap: 6px; cursor: pointer; font-size: 0.76rem; color: var(--quiet); min-width: 0; }
  .topo:focus-visible { outline: 2px solid var(--pri); outline-offset: 2px; border-radius: var(--r-ctl); }
  .num { flex: none; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; background: var(--pri); color: var(--on-pri); font: 600 0.68rem/18px var(--sans); text-align: center; }
  .onde { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  blockquote { margin: 0; padding: 1px 0 1px 9px; border-left: 3px solid var(--line); font: 400 0.78rem/1.45 var(--mono); color: var(--quiet); white-space: pre-wrap; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  blockquote.riscado { text-decoration: line-through; }
  .texto { margin: 0; font-size: 0.86rem; line-height: 1.5; overflow-wrap: anywhere; white-space: pre-wrap; }
  textarea { font-size: 0.86rem; }
  .acoes { display: flex; justify-content: flex-end; gap: 4px; }
  .acoes .btn { height: 26px; }
</style>
