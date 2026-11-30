<script lang="ts">
  import Selo from "../Selo.svelte";
  import type { Estado } from "../../lib/estado.svelte";

  let { estado }: { estado: Estado } = $props();
  const historico = $derived(
    estado.itens
      .filter((it) => estado.respostas[it.id] && estado.estadoDe(it.id) !== "espera")
      .map((it) => {
        const r = estado.respostas[it.id];
        const op = it.tipo === "decidir" ? it.opcoes.find((o) => o.id === r.opcao)?.rotulo : undefined;
        const n = r.anotacoes?.length ?? 0;
        return { it, r, nota: [op, r.texto, n === 1 ? "1 anotação" : n ? `${n} anotações` : ""].filter(Boolean).join(" · ") };
      })
      .sort((a, b) => b.r.em.localeCompare(a.r.em)),
  );
</script>

<div class="nesta">
  <div class="cab"><span class="forte" id="nesta-titulo">Nesta sessão</span><span class="quiet">{historico.length === 1 ? "1 resposta" : `${historico.length} respostas`}</span></div>
  {#if !historico.length}<p class="quiet vazio">Nada respondido ainda.</p>{/if}
  <ul aria-labelledby="nesta-titulo">
    {#each historico as h (h.it.id)}
      <li>
        <button class="linha" class:atual={h.it.id === estado.atualId} onclick={() => estado.ir(h.it.id)}>
          <span class="topo"><Selo estado={estado.estadoDe(h.it.id)} curto /><span class="tit">{h.it.titulo}</span></span>
          {#if h.nota}<span class="quiet clamp2 nota">{h.nota}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
</div>

<style>
  .nesta { padding: 12px 6px 14px; }
  .cab { display: flex; justify-content: space-between; padding: 0 8px 6px; font-size: 0.78rem; }
  .forte { font-weight: 600; }
  .vazio { margin: 0; padding: 0 8px; font-size: 0.82rem; }
  ul { list-style: none; margin: 0; padding: 0; }
  .linha { display: flex; flex-direction: column; gap: 3px; padding: 8px; border-radius: var(--r-base); width: 100%; border: 0; background: transparent; text-align: left; cursor: pointer; font-family: inherit; }
  .linha:hover { background: var(--mist); }
  .linha.atual { background: var(--sel); }
  .topo { display: flex; align-items: center; gap: 8px; width: 100%; min-width: 0; }
  .tit { font-size: 0.84rem; line-height: 1.4; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nota { font-size: 0.8rem; line-height: 1.45; }
</style>
