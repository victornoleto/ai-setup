<script lang="ts">
  // A conversa de uma anotação: o texto do dono e, da rodada 2 em diante, a réplica do agente com o estado em palavra.
  import Icon from "../Icon.svelte";
  import type { Mensagem } from "../../lib/tipos";

  let { mensagens }: { mensagens: Mensagem[] } = $props();
  const ESTADO = {
    feito: { icone: "check", palavra: "Feito" },
    respondido: { icone: "comentario", palavra: "Respondido" },
    pendente: { icone: "relogio", palavra: "Pendente" },
  } as const;
  // Com mais de uma mensagem, cada uma diz de quem é e de qual rodada.
  const rotular = $derived(mensagens.length > 1);
</script>

{#if mensagens.length}
  <ol class="conversa">
    {#each mensagens as m, i (i)}
      {#if m.de === "agente"}
        {@const e = m.estado ? ESTADO[m.estado] : null}
        <li class="msg agente">
          <span class="quem">
            <Icon name="resposta" size={12} /><span class="nome">Agente</span>
            {#if e}<span class="estado"><Icon name={e.icone} size={11} traco={2.5} />{e.palavra}</span>{/if}
            {#if m.commit}<code class="commit">{m.commit.slice(0, 7)}</code>{/if}
          </span>
          <p>{m.texto}</p>
        </li>
      {:else}
        <li class="msg dono">
          {#if rotular}<span class="quem"><span class="nome">Você</span><span class="quiet">rodada {m.rodada}</span></span>{/if}
          <p>{m.texto}</p>
        </li>
      {/if}
    {/each}
  </ol>
{/if}

<style>
  .conversa { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .msg { display: flex; flex-direction: column; gap: 2px; }
  .msg p { margin: 0; font-size: 0.86rem; line-height: 1.5; overflow-wrap: anywhere; white-space: pre-wrap; }
  .agente { margin-left: 10px; padding: 7px 9px 8px; border-radius: var(--r-base); background: var(--mist); }
  .quem { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; font-size: 0.72rem; line-height: 1.4; color: var(--quiet); }
  .nome { font-weight: 600; color: var(--ink); }
  .estado { display: inline-flex; align-items: center; gap: 3px; height: 18px; padding: 0 6px; border-radius: var(--r-ctl); background: var(--paper); color: var(--ink); font-weight: 500; box-shadow: 0 0 0 1px var(--line); }
  .commit { font-size: 0.7rem; background: transparent; padding: 0; }
</style>
