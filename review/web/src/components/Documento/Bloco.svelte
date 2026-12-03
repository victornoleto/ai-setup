<script lang="ts">
  import CartaoDecidir from "./CartaoDecidir.svelte";
  import Evidencia from "./Evidencia.svelte";
  import { alvoDe, anotavel } from "../../lib/anotador.svelte";
  import { md } from "../../lib/md";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Bloco } from "../../lib/tipos";

  let { bloco, indice, secao, estado, onAbrirEvidencia }: {
    bloco: Bloco; indice: number; secao: string; estado: Estado; onAbrirEvidencia: (secao: string, bloco: number) => void;
  } = $props();
</script>

{#if bloco.tipo === "md"}
  <!-- md() sanitiza: o texto é do agente -->
  <div class="md prosa" use:anotavel={alvoDe(secao, indice)}>{@html md(bloco.texto)}</div>
{:else if bloco.tipo === "decidir"}
  <CartaoDecidir {bloco} {estado} />
{:else}
  <Evidencia {bloco} {secao} {indice} onabrir={() => onAbrirEvidencia(secao, indice)} />
{/if}
