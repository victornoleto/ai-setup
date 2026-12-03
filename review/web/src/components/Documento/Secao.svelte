<script lang="ts">
  // Uma seção (##) do documento: a unidade de aprovação. O cabeçalho fica preso no topo enquanto ela está em leitura.
  import Icon from "../Icon.svelte";
  import Selo from "../Selo.svelte";
  import Blocos from "./Blocos.svelte";
  import { anotador } from "../../lib/anotador.svelte";
  import { partesTitulo } from "../../lib/fmt";
  import { estadoSelo } from "../../lib/regras";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Secao } from "../../lib/tipos";

  let { secao, estado, estreito, onAbrirEvidencia }: {
    secao: Secao; estado: Estado; estreito: boolean; onAbrirEvidencia: (secao: string, bloco: number) => void;
  } = $props();
  const t = $derived(partesTitulo(secao.titulo));
  const selo = $derived(estadoSelo(secao));
  let corpo = $state<HTMLElement>();

  // Os ### do texto ganham o id do sumário, na ordem em que aparecem (o html do agente não traz id).
  $effect(() => {
    const subs = secao.subtitulos;
    corpo?.querySelectorAll(".prosa h3").forEach((h, i) => subs[i] && (h.id = subs[i].id));
  });
</script>

<section class="secao" data-secao-doc={secao.id} aria-labelledby="t-{secao.id}">
  <header class="cab">
    <h2 id="t-{secao.id}">{#if t.commit}<span class="commit">{t.commit}</span>{" "}{/if}{t.texto}</h2>
    <div class="acoes">
      <!-- "Espera você" já está no botão de aprovar; aqui o selo só avisa o que mudou desde o último envio -->
      {#if selo === "mudou" || selo === "nova"}<Selo estado={selo} />{/if}
      <button class="btn sm ghost" onclick={(e) => anotador.comentarSecao(secao.id, e.currentTarget)} aria-label="Comentar a seção">
        <Icon name="comentario" size={14} />Comentar</button>
      {#if selo === "aprovada"}
        <button class="btn sm feita" onclick={() => estado.desaprovar(secao.id)}>
          <Icon name="check" size={14} traco={2.5} />Aprovada <span class="quiet">· desfazer</span></button>
      {:else}
        <button class="btn sm pri" onclick={() => estado.aprovar(secao.id)} aria-label="Aprovar seção (A)">
          <Icon name="check" size={14} traco={2.5} />Aprovar seção {#if !estreito}<kbd>A</kbd>{/if}</button>
      {/if}
    </div>
  </header>
  <div class="corpo" bind:this={corpo}>
    <Blocos blocos={secao.blocos} secao={secao.id} {estado} {onAbrirEvidencia} />
  </div>
</section>

<style>
  .secao { border-top: 1px solid var(--line); }
  /* Preso ao topo da coluna: sangra até as bordas do cartão para o texto não aparecer dos lados ao rolar. */
  .cab {
    position: sticky; top: 0; z-index: 3; display: flex; align-items: center; gap: 8px 16px; flex-wrap: wrap;
    margin: 0 calc(-1 * var(--doc-pad)); padding: 14px var(--doc-pad) 10px; background: var(--paper);
  }
  /* o fio de baixo só existe enquanto há texto passando por trás: sombra curta em vez de borda fixa */
  .cab::after { content: ""; position: absolute; inset: auto 0 -8px; height: 8px; pointer-events: none; background: linear-gradient(var(--paper), transparent); }
  h2 { flex: 1 1 240px; min-width: 0; margin: 0; font-size: 1.125rem; font-weight: 600; line-height: 1.35; letter-spacing: -0.015em; text-wrap: balance; }
  .commit { font: 500 0.8125rem var(--mono); color: var(--quiet); letter-spacing: 0; padding: 1px 5px; border-radius: var(--r-ctl); background: var(--mist); vertical-align: 1px; }
  .acoes { display: flex; align-items: center; gap: 6px; flex: none; }
  .feita { border-color: var(--pri); }
  .feita .quiet { font-weight: 400; }
  .corpo { display: flex; flex-direction: column; gap: 16px; padding: 6px 0 28px; }
  :global(.estreito) .acoes { flex: 1 1 100%; justify-content: flex-end; }
</style>
