<script lang="ts">
  import Selo from "../Selo.svelte";
  import { ESTADO_PALAVRA } from "../../lib/fmt";
  import type { EstadoResposta, Item } from "../../lib/tipos";

  let { item, n, estado, atual, naoSalvo, onclick }: {
    item: Item; n: number; estado: EstadoResposta | "espera"; atual: boolean; naoSalvo: boolean; onclick: () => void;
  } = $props();
</script>

<button class="linha" class:atual aria-current={atual ? "true" : undefined}
  aria-label="{n}. {item.titulo} — {ESTADO_PALAVRA[estado]}{naoSalvo ? ' (não salvo)' : ''}" {onclick}>
  <span class="topo">
    <span class="quiet meta">{n} · {item.tipo === "validar" ? "Validar" : "Decidir"}{naoSalvo ? " · não salvo" : ""}</span>
    <Selo {estado} curto />
  </span>
  <span class="clamp2 titulo" class:forte={atual}>{item.titulo}</span>
</button>

<style>
  .linha {
    display: flex; flex-direction: column; gap: 2px; padding: 8px 10px 9px; margin: 1px 6px; width: calc(100% - 12px);
    border: 0; border-radius: var(--r-base); text-align: left; background: transparent; cursor: pointer;
    font-family: inherit; color: inherit; transition: background-color 120ms ease;
  }
  .linha:hover { background: var(--mist); }
  .linha.atual { background: var(--sel); }
  .topo { display: flex; align-items: center; gap: 8px; width: 100%; }
  .meta { font-size: 0.6875rem; line-height: 1.3; flex: 1; font-variant-numeric: tabular-nums; }
  .titulo { font-size: 0.8125rem; line-height: 1.4; }
  .forte { font-weight: 600; }
</style>
