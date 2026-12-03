<script lang="ts">
  // O que vai no envio, antes de enviar: como a revisão vai, as contagens, os pedidos abertos e o comentário geral.
  import Icon, { type NomeIcone } from "./Icon.svelte";
  import ComentarioGeral from "./Painel/ComentarioGeral.svelte";
  import { PALAVRA_TIPO, anotador, descreverAlvo } from "../lib/anotador.svelte";
  import { plural } from "../lib/fmt";
  import { aberto, decisoesDe } from "../lib/regras";
  import type { Estado } from "../lib/estado.svelte";
  import type { Bloco, Veredito } from "../lib/tipos";

  let { estado }: { estado: Estado } = $props();

  const p = $derived(estado.progresso);
  const abertos = $derived(estado.pedidosAbertos);
  const respondidos = $derived(estado.anotacoes.filter((a) => a.tipo !== "joinha" && !aberto(a)).length);
  const joinhas = $derived(estado.anotacoes.filter((a) => a.tipo === "joinha").length);
  const perguntas = $derived([...decisoesDe(estado.abertura), ...estado.secoes.flatMap((s) => decisoesDe(s.blocos))]);
  const decididas = $derived(perguntas.filter((id) => id in estado.decisoes).length);
  const semDecidir = $derived(perguntas.length - decididas);

  const porTipo = $derived(
    ([["comentario", "comentário", "comentários"], ["pergunta", "pergunta", "perguntas"], ["riscar", "risco", "riscos"]] as const)
      .map(([tipo, um, varios]) => [abertos.filter((a) => a.tipo === tipo).length, um, varios] as const)
      .filter(([n]) => n > 0)
      .map(([n, um, varios]) => plural(n, um, varios))
      .join(", "),
  );

  const VAI: Record<Veredito, { icone: NomeIcone; palavra: string }> = {
    aprovada: { icone: "check", palavra: "aprovada" },
    mudancas: { icone: "lapis", palavra: "com mudanças pedidas" },
    pendente: { icone: "relogio", palavra: "pendente" },
  };
  const vai = $derived(VAI[estado.veredito]);
  // O porquê do veredito, em uma linha.
  const motivo = $derived.by(() => {
    if (estado.veredito === "aprovada") return "tudo aprovado, nenhum pedido aberto.";
    if (estado.veredito === "mudancas")
      return `${plural(abertos.length, "pedido aberto", "pedidos abertos")}. O agente aplica e abre a versão nova.`;
    const falta = [
      p.faltando ? plural(p.faltando, "seção", "seções") : "",
      semDecidir ? plural(semDecidir, "decisão", "decisões") : "",
    ].filter(Boolean);
    return `${p.faltando + semDecidir === 1 ? "falta" : "faltam"} ${falta.join(" e ")}.`;
  });

  const secoesPorId = $derived(
    new Map<string, { titulo: string; blocos: Bloco[] }>([
      ["inicio", { titulo: "Abertura", blocos: estado.abertura }],
      ...estado.secoes.map((s) => [s.id, s] as [string, typeof s]),
    ]),
  );

  // O documento por baixo fica inerte: o foco vem para cá.
  let raiz = $state<HTMLElement>();
  $effect(() => raiz?.focus());
</script>

<section class="rolagem" aria-labelledby="resumo-titulo" tabindex="-1" bind:this={raiz}>
  <div class="resumo">
    <h1 id="resumo-titulo">Resumo da revisão</h1>

    <div class="vai {estado.veredito}">
      <span class="marca"><Icon name={vai.icone} size={18} traco={2.25} /></span>
      <p>
        <span class="frase">Vai como: <strong>{vai.palavra}</strong></span>
        <span class="motivo">{motivo}</span>
      </p>
    </div>

    <dl class="contas">
      <div data-conta="secoes">
        <dt>Seções</dt>
        <dd>{p.aprovadas} de {p.total} aprovadas{#if p.faltando}<span class="quiet">{" · "}{p.faltando} faltando</span>{/if}</dd>
      </div>
      <div data-conta="pedidos">
        <dt>Pedidos</dt>
        <dd>
          {abertos.length ? plural(abertos.length, "aberto", "abertos") : "Nenhum aberto"}{#if porTipo}<span class="quiet">{" · "}{porTipo}</span>{/if}{#if respondidos}<span class="quiet">{" · "}{plural(respondidos, "respondido", "respondidos")} pelo agente</span>{/if}
        </dd>
      </div>
      <div data-conta="joinhas">
        <dt>Joinhas</dt>
        <dd>{joinhas}</dd>
      </div>
      {#if perguntas.length}
        <div data-conta="decisoes">
          <dt>Decisões</dt>
          <dd>{decididas} de {perguntas.length} respondidas</dd>
        </div>
      {/if}
    </dl>

    {#if p.faltando && !abertos.length}
      <div class="faltam">
        <button class="btn" onclick={() => estado.aprovarFaltantes()}>
          <Icon name="check" size={15} traco={2.5} />{p.faltando === 1 ? "Aprovar a seção que falta" : `Aprovar as ${p.faltando} seções que faltam`}</button>
        <span class="quiet">Vale como ter lido e aceito cada uma.</span>
      </div>
    {/if}

    {#if abertos.length}
      <div class="bloco">
        <h2 id="resumo-pedidos">Pedidos abertos</h2>
        <ol class="pedidos" aria-labelledby="resumo-pedidos">
          {#each abertos as an (an.id)}
            {@const s = secoesPorId.get(an.secao)}
            <li>
              <button class="pedido" onclick={() => anotador.focar(an.id)} title="Mostrar no documento">
                <span class="num">{estado.numero(an.id)}</span>
                <span class="corpo">
                  <span class="onde">
                    <Icon name={an.tipo} size={13} /><span class="tipo">{PALAVRA_TIPO[an.tipo]}</span>
                    <span class="alvo">· {s?.titulo ?? "Seção que saiu do documento"} · {descreverAlvo(an, s?.blocos)}</span>
                  </span>
                  {#if an.trecho}<span class="trecho" class:riscado={an.tipo === "riscar"}>{an.trecho}</span>{/if}
                  {#if an.conversa.at(-1)?.texto}<span class="texto">{an.conversa.at(-1)?.texto}</span>{/if}
                </span>
              </button>
            </li>
          {/each}
        </ol>
      </div>
    {/if}

    <ComentarioGeral {estado} id="comentario-geral-resumo" />
  </div>

  <div class="pe">
    <div class="botoes">
      <button class="btn pri" disabled={estado.enviando} onclick={() => estado.enviar()}>
        <Icon name="enviar" size={15} />{estado.enviando ? "Enviando…" : "Enviar"} <kbd>Ctrl+Enter</kbd></button>
      <button class="btn ghost" onclick={() => estado.voltar()}>Voltar <kbd>Esc</kbd></button>
    </div>
  </div>
</section>

<style>
  .rolagem { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; outline: none; }
  .resumo { flex: 1; width: 100%; max-width: 680px; margin: 0 auto; padding: 32px 32px 24px; display: flex; flex-direction: column; gap: 20px; }
  h1 { margin: 0; font-size: 1.375rem; font-weight: 700; line-height: 1.3; letter-spacing: -0.025em; }
  h2 { margin: 0; font-size: 0.8125rem; font-weight: 600; }
  p { margin: 0; }

  .vai { display: flex; align-items: center; gap: 14px; padding: 14px 16px; border-radius: var(--r-card); background: var(--paper); box-shadow: var(--card-shadow); }
  .marca { flex: none; width: 36px; height: 36px; border-radius: 18px; display: grid; place-items: center; border: 1px solid transparent; }
  /* a mesma gramática dos selos: âmbar + relógio espera, tinta + lápis mudou, primário + check aprovada */
  .pendente .marca { background: var(--amb-bg); color: var(--amb-tx); }
  .mudancas .marca { background: var(--paper); color: var(--ink); border-color: var(--ink); }
  .aprovada .marca { background: var(--pri); color: var(--on-pri); }
  .vai p { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .frase { font-size: 1rem; line-height: 1.4; }
  .frase strong { font-weight: 650; }
  .motivo { font-size: 0.8125rem; line-height: 1.45; color: var(--quiet); }

  .contas { margin: 0; display: grid; grid-template-columns: max-content 1fr; gap: 0 20px; }
  .contas > div { display: grid; grid-template-columns: subgrid; grid-column: 1 / -1; padding: 9px 4px; border-top: 1px solid var(--line); }
  .contas > div:last-child { border-bottom: 1px solid var(--line); }
  dt { font-size: 0.8125rem; color: var(--quiet); }
  dd { margin: 0; font-size: 0.875rem; font-weight: 500; font-variant-numeric: tabular-nums; }
  dd .quiet { font-weight: 400; }

  .faltam { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; font-size: 0.8125rem; }

  .bloco { display: flex; flex-direction: column; gap: 8px; }
  .pedidos { list-style: none; margin: 0; padding: 0; border-radius: var(--r-card); background: var(--paper); box-shadow: var(--card-shadow); overflow: hidden; }
  .pedidos li + li { border-top: 1px solid var(--line); }
  .pedido { all: unset; box-sizing: border-box; width: 100%; display: flex; align-items: flex-start; gap: 10px; padding: 10px 14px 11px 12px; cursor: pointer; transition: background-color 140ms ease; }
  .pedido:hover { background: var(--mist); }
  .pedido:focus-visible { outline: 2px solid var(--pri); outline-offset: -2px; border-radius: var(--r-card); }
  .num { flex: none; min-width: 18px; height: 18px; margin-top: 1px; padding: 0 5px; border-radius: 999px; background: var(--pri); color: var(--on-pri); font: 600 0.68rem/18px var(--sans); text-align: center; font-variant-numeric: tabular-nums; }
  .corpo { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .onde { display: flex; align-items: center; gap: 6px; min-width: 0; font-size: 0.76rem; color: var(--quiet); }
  .tipo { flex: none; font-weight: 600; color: var(--ink); }
  .alvo { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .trecho { padding-left: 9px; border-left: 1px solid var(--stripe); font-size: 0.8rem; line-height: 1.45; color: var(--quiet); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .trecho.riscado { text-decoration: line-through; }
  .texto { font-size: 0.875rem; line-height: 1.5; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }

  /* Enviar fica à mão mesmo com a lista comprida. */
  .pe { position: sticky; bottom: 0; flex: none; background: var(--page); border-top: 1px solid var(--line); }
  .botoes { max-width: 680px; margin: 0 auto; padding: 12px 32px; display: flex; gap: 8px; flex-wrap: wrap; }

  @media (max-width: 720px) {
    .resumo { padding: 20px 16px; }
    .botoes { padding: 10px 16px; }
  }
</style>
