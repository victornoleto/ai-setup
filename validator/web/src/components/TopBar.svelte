<script lang="ts">
  import Icon from "./Icon.svelte";
  import { hora } from "../lib/fmt";
  import { aplicarTema, type Tema } from "../lib/tema";
  import type { Estado } from "../lib/estado.svelte";

  let { estado, estreito }: { estado: Estado; estreito: boolean } = $props();
  let tema = $state<Tema>((document.documentElement.dataset.theme as Tema) ?? "light");

  function alternarTema() {
    tema = tema === "dark" ? "light" : "dark";
    aplicarTema(tema);
  }
</script>

<header class="topo">
  <span class="marca">validator</span>
  {#if !estreito}<span class="quiet caminho" title={estado.pasta}>{estado.pasta}</span>{/if}
  <span class="esp"></span>
  {#if estado.erro}
    <span class="erro" role="alert"><Icon name="alerta" size={14} />{estado.erro}
      <button class="btn ghost sm" onclick={() => estado.limparErro()}>Fechar</button></span>
  {:else if estado.salvoEm}
    <span class="quiet salvo" aria-live="polite"><Icon name="check" size={13} />Salvo<span class:vh={estreito}>{" "}às {hora(estado.salvoEm)}</span></span>
  {/if}
  <button class="btn ghost sm" onclick={alternarTema} aria-label={tema === "dark" ? "Mudar para tema claro" : "Mudar para tema escuro"}>
    <Icon name={tema === "dark" ? "sol" : "lua"} size={15} />
  </button>
  {#if !estreito}
    <button class="btn ghost sm" onclick={() => estado.abrirResumo()}>Resumo <kbd>R</kbd></button>
  {/if}
  <button class="btn pri sm" onclick={() => estado.abrirResumo()}><Icon name="enviar" size={14} />Enviar<span class:vh={estreito}>{" "}respostas</span></button>
</header>

<style>
  .topo {
    height: 48px; flex: none; display: flex; align-items: center; gap: 10px; padding: 0 12px 0 16px;
    border-bottom: 1px solid var(--line); background: var(--paper); min-width: 0;
  }
  .marca { font-weight: 600; letter-spacing: -0.01em; font-size: 0.9375rem; }
  .caminho { font: 400 0.75rem var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .esp { flex: 1; }
  .salvo, .erro { display: inline-flex; align-items: center; gap: 6px; font-size: 0.78rem; white-space: nowrap; }
  .erro { color: var(--ink); font-weight: 500; white-space: normal; }
</style>
