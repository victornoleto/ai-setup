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
    display: flex; flex-direction: column; gap: 3px; padding: 9px 12px 10px; width: 100%; border: 0;
    text-align: left; background: transparent; cursor: pointer; font-family: inherit; color: inherit;
  }
  .linha:hover { background: var(--mist); }
  .linha.atual { background: var(--sel); }
  .topo { display: flex; align-items: center; gap: 8px; width: 100%; }
  .meta { font-size: 0.74rem; line-height: 1.3; flex: 1; }
  .titulo { font-size: 0.88rem; line-height: 1.4; }
  .forte { font-weight: 500; }
</style>
