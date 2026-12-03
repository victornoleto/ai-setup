<script lang="ts">
  // Coluna da direita: as anotações da seção em leitura, depois as das outras, e o comentário geral.
  import Cartao from "./Cartao.svelte";
  import ComentarioGeral from "./ComentarioGeral.svelte";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Anotacao, Bloco } from "../../lib/tipos";

  // semTitulo: na tela estreita o painel abre por cima, e quem abre já mostra o título.
  let { estado, semTitulo = false }: { estado: Estado; semTitulo?: boolean } = $props();

  type Grupo = { id: string; titulo: string; blocos: Bloco[]; itens: Anotacao[] };
  const grupos = $derived.by<Grupo[]>(() => {
    const todos = [{ id: "inicio", titulo: "Abertura", blocos: estado.abertura }, ...estado.secoes];
    const conhecidos = new Set(todos.map((s) => s.id));
    const lista = todos.map((s) => ({ id: s.id, titulo: s.titulo, blocos: s.blocos, itens: estado.anotacoesDe(s.id) }));
    // Seção que saiu do documento numa rodada nova: a conversa dela continua valendo.
    const orfas = estado.anotacoes.filter((a) => !conhecidos.has(a.secao));
    if (orfas.length) lista.push({ id: "", titulo: "Seção que saiu do documento", blocos: [], itens: orfas });
    return lista;
  });
  const aqui = $derived(grupos.find((g) => g.id === estado.atualId));
  const outras = $derived(grupos.filter((g) => g.id !== estado.atualId && g.itens.length));
  const total = $derived(estado.anotacoes.length);
</script>

{#if !semTitulo}
  <div class="cab">
    <h2>Anotações</h2>
    <span class="quiet conta">{total}</span>
  </div>
{/if}
<div class="corpo" class:semTitulo>
  {#if !total}
    <p class="quiet vazio">Selecione uma palavra ou uma frase do texto para comentar ali. No diff, clique no número da linha.
      Na imagem ampliada, <kbd>G</kbd> marca uma região.</p>
  {/if}
  {#if aqui && (total > 0)}
    <section class="grupo">
      <h3>Nesta seção <span class="quiet">({aqui.itens.length})</span></h3>
      {#if aqui.itens.length}
        <ol>{#each aqui.itens as an (an.id)}<Cartao {an} {estado} blocos={aqui.blocos} />{/each}</ol>
      {:else}
        <p class="quiet nada">Nenhuma em “{aqui.titulo}”.</p>
      {/if}
    </section>
  {/if}
  {#if outras.length}
    <section class="grupo">
      <h3>Outras seções <span class="quiet">({outras.reduce((n, g) => n + g.itens.length, 0)})</span></h3>
      {#each outras as g (g.id)}
        <div class="sub">
          {#if g.id && g.id !== "inicio"}
            <button class="secao" onclick={() => estado.ir(g.id)} title="Ir à seção">{g.titulo}</button>
          {:else}
            <span class="secao fixa">{g.titulo}</span>
          {/if}
          <ol>{#each g.itens as an (an.id)}<Cartao {an} {estado} blocos={g.blocos} />{/each}</ol>
        </div>
      {/each}
    </section>
  {/if}
  <ComentarioGeral {estado} />
</div>

<style>
  .cab { flex: none; display: flex; align-items: baseline; justify-content: space-between; padding: 14px 16px 10px; }
  h2 { margin: 0; font-size: 0.8125rem; font-weight: 600; }
  .conta { font-size: 0.78rem; font-variant-numeric: tabular-nums; }
  .corpo { flex: 1; min-height: 0; overflow-y: auto; padding: 2px 12px 16px; display: flex; flex-direction: column; gap: 18px; }
  .corpo.semTitulo { padding-top: 14px; }
  .vazio { margin: 0 4px; font-size: 0.8125rem; line-height: 1.55; }
  .grupo { display: flex; flex-direction: column; gap: 8px; }
  h3 { margin: 0 4px; font-size: 0.75rem; font-weight: 600; }
  h3 .quiet { font-weight: 400; font-variant-numeric: tabular-nums; }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .nada { margin: 0 4px; font-size: 0.8rem; }
  .sub { display: flex; flex-direction: column; gap: 6px; }
  .secao {
    all: unset; margin: 0 4px; font-size: 0.75rem; line-height: 1.4; color: var(--quiet); cursor: pointer;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap; transition: color 140ms ease;
  }
  button.secao:hover { color: var(--ink); text-decoration: underline; }
  button.secao:focus-visible { outline: 2px solid var(--pri); outline-offset: 2px; border-radius: var(--r-ctl); }
  .secao.fixa { cursor: default; }
</style>
