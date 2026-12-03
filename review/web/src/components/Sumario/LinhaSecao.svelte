<script lang="ts">
  import Icon from "../Icon.svelte";
  import Selo from "../Selo.svelte";
  import { SELO, partesTitulo, plural } from "../../lib/fmt";
  import { estadoSelo } from "../../lib/regras";
  import type { Secao } from "../../lib/tipos";

  let { secao, atual, anotacoes, onclick }: { secao: Secao; atual: boolean; anotacoes: number; onclick: () => void } = $props();
  const selo = $derived(estadoSelo(secao));
  const t = $derived(partesTitulo(secao.titulo));
  const nome = $derived(`${secao.titulo} — ${SELO[selo].longo}${anotacoes ? `, ${plural(anotacoes, "anotação", "anotações")}` : ""}`);
</script>

<button class="linha" class:atual data-secao={secao.id} aria-current={atual ? "true" : undefined} aria-label={nome} {onclick}>
  <span class="titulo clamp2" class:forte={atual}>{#if t.commit}<span class="commit">{t.commit}</span>{" "}{/if}{t.texto}</span>
  <span class="meta">
    <Selo estado={selo} curto />
    {#if anotacoes}<span class="quiet conta"><Icon name="comentario" size={12} />{anotacoes}</span>{/if}
  </span>
</button>

<style>
  .linha {
    display: flex; flex-direction: column; gap: 6px; padding: 8px 10px 9px; width: 100%;
    border: 0; border-radius: var(--r-base); text-align: left; background: transparent; cursor: pointer;
    font-family: inherit; color: inherit; transition: background-color 140ms ease;
  }
  .linha:hover { background: var(--mist); }
  .linha.atual { background: var(--sel); }
  .titulo { font-size: 0.8125rem; line-height: 1.4; }
  .forte { font-weight: 600; }
  .commit { font: 500 0.72rem var(--mono); color: var(--quiet); }
  .meta { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .conta { display: inline-flex; align-items: center; gap: 4px; font-size: 0.75rem; font-variant-numeric: tabular-nums; }
</style>
