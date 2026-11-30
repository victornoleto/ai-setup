<script lang="ts">
  import Icon from "../Icon.svelte";
  import Selo from "../Selo.svelte";
  import RespostaValidar from "./RespostaValidar.svelte";
  import RespostaDecidir from "./RespostaDecidir.svelte";
  import NestaSessao from "./NestaSessao.svelte";
  import Anotacoes from "./Anotacoes.svelte";
  import type { Acoes } from "../../lib/acoes";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Item } from "../../lib/tipos";

  let { estado, acoes, item, variante }: { estado: Estado; acoes: Acoes; item: Item; variante: "lateral" | "faixa" } = $props();
</script>

{#if variante === "lateral"}
  <aside class="lateral" aria-label="Sua resposta">
    <div class="cab"><span class="forte">Sua resposta</span><Selo estado={estado.estadoDe(item.id)} /></div>
    <div class="corpo">
      <div class="acoes">
        {#if item.tipo === "validar"}
          <RespostaValidar {estado} {acoes} {item} />
        {:else}
          <RespostaDecidir {estado} {acoes} {item} />
        {/if}
        <button class="btn ghost cheio" onclick={() => acoes.pular()} aria-label="Pular por agora (P)"><Icon name="pular" size={15} />Pular por agora <kbd>P</kbd></button>
      </div>
      <Anotacoes {estado} {item} />
      <NestaSessao {estado} />
    </div>
  </aside>
{:else}
  <aside class="faixa" aria-label="Sua resposta">
    {#if estado.anotacoesDe(item.id).length}
      <button class="n-anot" onclick={() => document.getElementById("anotacoes")?.scrollIntoView({ block: "start", behavior: "smooth" })}>
        <Icon name="comentario" size={13} />{estado.anotacoesDe(item.id).length === 1 ? "1 anotação" : `${estado.anotacoesDe(item.id).length} anotações`} neste item
        <span class="ver">Ver</span></button>
    {/if}
    {#if item.tipo === "validar"}
      <RespostaValidar {estado} {acoes} {item} faixa />
    {:else}
      <RespostaDecidir {estado} {acoes} {item} faixa />
    {/if}
  </aside>
{/if}

<style>
  .lateral { width: 340px; flex: none; display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--line); background: var(--paper); }
  .cab { flex: none; height: 44px; display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 0 14px; border-bottom: 1px solid var(--line); }
  .forte { font-weight: 600; font-size: 0.8125rem; }
  .corpo { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; }
  .acoes { padding: 14px; display: flex; flex-direction: column; gap: 10px; border-bottom: 1px solid var(--line); }
  .cheio { width: 100%; }
  .n-anot { all: unset; align-self: flex-start; display: inline-flex; align-items: center; gap: 6px; font-size: 0.78rem; color: var(--quiet); cursor: pointer; }
  .n-anot:focus-visible { outline: 2px solid var(--pri); outline-offset: 2px; border-radius: var(--r-ctl); }
  .ver { color: var(--ink); font-weight: 600; text-decoration: underline; text-underline-offset: 2px; }
  .faixa { flex: none; display: flex; flex-direction: column; gap: 8px; padding: 10px 12px 12px; border-top: 1px solid var(--line); background: var(--paper); }
</style>
