<script lang="ts">
  import Icon from "./Icon.svelte";
  import { hora } from "../lib/fmt";
  import { decisoesDe } from "../lib/regras";
  import { aplicarTema, type Tema } from "../lib/tema";
  import type { Estado } from "../lib/estado.svelte";

  let { estado, estreito }: { estado: Estado; estreito: boolean } = $props();
  let tema = $state<Tema>((document.documentElement.dataset.theme as Tema) ?? "light");

  function alternarTema() {
    tema = tema === "dark" ? "light" : "dark";
    aplicarTema(tema);
  }

  const p = $derived(estado.progresso);
  const repositorio = $derived(estado.cabecalho.repositorio ?? estado.pasta);
  const nome = $derived(repositorio.replace(/\/+$/, "").split("/").pop() || repositorio);
  // "Aprovar entrega" sem pedido aberto nem decisão sem resposta; senão, "Enviar anotações". Os dois abrem o Resumo.
  const semPendencia = $derived(
    estado.pedidosAbertos.length === 0 &&
      [...decisoesDe(estado.abertura), ...estado.secoes.flatMap((s) => decisoesDe(s.blocos))].every((id) => id in estado.decisoes),
  );
</script>

<header class="topo">
  <span class="marca">review</span>
  {#if !estreito}
    <span class="onde" title={repositorio}>
      <span class="repo">{nome}</span>{#if estado.cabecalho.alvo}<span class="alvo">{estado.cabecalho.alvo}</span>{/if}
    </span>
    {#if estado.rodada > 1}<span class="rodada">Rodada {estado.rodada}</span>{/if}
  {/if}
  <span class="esp"></span>
  {#if estado.erro}
    <span class="erro" role="alert"><Icon name="alerta" size={14} />{estado.erro}
      <button class="btn ghost sm" onclick={() => estado.limparErro()}>Fechar</button></span>
  {:else}
    <span class="prog" aria-live="polite">
      {#if estreito}{p.aprovadas}/{p.total}<span class="vh"> seções aprovadas</span>{:else}{p.aprovadas} de {p.total} seções aprovadas{/if}
    </span>
    {#if estado.salvoEm && !estreito}
      <span class="quiet salvo"><Icon name="check" size={13} />Salvo às {hora(estado.salvoEm)}</span>
    {/if}
  {/if}
  <button class="btn ghost sm" onclick={alternarTema} aria-label={tema === "dark" ? "Mudar para tema claro" : "Mudar para tema escuro"}>
    <Icon name={tema === "dark" ? "sol" : "lua"} size={15} />
  </button>
  <button class="btn pri sm" onclick={() => estado.abrirResumo()} disabled={estado.tela === "resumo"} aria-label="{semPendencia ? 'Aprovar entrega' : 'Enviar anotações'} (R)">
    <Icon name={semPendencia ? "check" : "enviar"} size={14} traco={semPendencia ? 2.5 : 2} />
    {#if estreito}{semPendencia ? "Aprovar" : "Enviar"}{:else}{semPendencia ? "Aprovar entrega" : "Enviar anotações"}{/if}
  </button>
</header>

<style>
  .topo {
    height: 48px; flex: none; display: flex; align-items: center; gap: 12px; padding: 0 12px 0 16px;
    border-bottom: 1px solid var(--line); background: var(--paper); min-width: 0;
  }
  .marca { font-weight: 600; letter-spacing: -0.01em; font-size: 0.9375rem; }
  .onde { display: flex; align-items: baseline; gap: 8px; min-width: 0; font: 400 0.75rem var(--mono); color: var(--quiet); white-space: nowrap; overflow: hidden; }
  .repo { color: var(--ink); font-weight: 500; }
  .alvo { overflow: hidden; text-overflow: ellipsis; }
  .rodada { flex: none; font-size: 0.72rem; font-weight: 500; padding: 1px 7px; border-radius: var(--r-ctl); border: 1px solid var(--line); white-space: nowrap; }
  .esp { flex: 1; }
  .prog { font-size: 0.8125rem; font-weight: 500; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .salvo, .erro { display: inline-flex; align-items: center; gap: 6px; font-size: 0.78rem; white-space: nowrap; }
  .erro { color: var(--ink); font-weight: 500; white-space: normal; }
</style>
