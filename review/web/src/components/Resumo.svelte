<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Estado } from "../lib/estado.svelte";

  let { estado }: { estado: Estado } = $props();
  const p = $derived(estado.progresso);
  const esperam = $derived(p.faltando + p.porEstado.pulado);
  const mudancas = $derived(estado.itens.filter((it) => estado.estadoDe(it.id) === "mudanca"));
  const observacoes = $derived(estado.itens.filter((it) => estado.estadoDe(it.id) !== "mudanca" && estado.anotacoesDe(it.id).length));
  const nAnot = (id: string) => estado.anotacoesDe(id).length;
  const plural = (n: number) => (n === 1 ? "1 anotação" : `${n} anotações`);
  const decisoes = $derived(
    estado.itens.flatMap((it) => {
      if (it.tipo !== "decidir" || estado.estadoDe(it.id) !== "decidido") return [];
      const r = estado.respostas[it.id];
      const op = it.opcoes.find((o) => o.id === r.opcao);
      return [{ it, resposta: op ? op.rotulo : "Outra resposta", nota: r.texto }];
    }),
  );
</script>

<div class="rolagem">
  <section class="resumo" aria-labelledby="resumo-titulo">
    <div class="topo">
      <h1 id="resumo-titulo">Resumo da sessão</h1>
      <p class="quiet">Tudo já está salvo. <strong>Enviar</strong> devolve as respostas ao agente que está esperando.</p>
    </div>
    <div class="contas">
      <div class="conta" data-testid="conta-aprovado"><b>{p.porEstado.aprovado}</b> <span class="quiet">aprovados</span></div>
      <div class="conta" data-testid="conta-decidido"><b>{p.porEstado.decidido}</b> <span class="quiet">decididos</span></div>
      <div class="conta mud" data-testid="conta-mudanca"><b>{p.porEstado.mudanca}</b> <span class="quiet">com mudança</span></div>
      <div class="conta pul" data-testid="conta-pulado"><b>{p.porEstado.pulado}</b> <span class="quiet">pulados</span></div>
      <div class="conta fal" data-testid="conta-faltando"><b>{p.faltando}</b> <span>faltando</span></div>
    </div>
    {#if mudancas.length}
      <section class="bloco">
        <h2>Mudanças pedidas</h2>
        {#each mudancas as it (it.id)}
          <button class="cartao" onclick={() => estado.ir(it.id)}>
            <span class="forte">{it.titulo}</span>
            {#if estado.respostas[it.id].texto}<span class="quiet nota">“{estado.respostas[it.id].texto}”</span>{/if}
            {#if nAnot(it.id)}<span class="quiet nota"><Icon name="comentario" size={12} /> {plural(nAnot(it.id))}</span>{/if}
          </button>
        {/each}
      </section>
    {/if}
    {#if observacoes.length}
      <section class="bloco">
        <h2>Com observações</h2>
        {#each observacoes as it (it.id)}
          <button class="cartao" onclick={() => estado.ir(it.id)}>
            <span class="forte">{it.titulo}</span><span class="quiet nota"><Icon name="comentario" size={12} /> {plural(nAnot(it.id))}</span>
          </button>
        {/each}
      </section>
    {/if}
    {#if decisoes.length}
      <section class="bloco">
        <h2>Decisões</h2>
        {#each decisoes as d (d.it.id)}
          <button class="cartao" onclick={() => estado.ir(d.it.id)}>
            <span class="quiet peq">{d.it.titulo}</span><span class="forte">{d.resposta}</span>
            {#if d.nota}<span class="quiet nota">“{d.nota}”</span>{/if}
          </button>
        {/each}
      </section>
    {/if}
    <section class="bloco">
      <label for="comentario-geral"><h2>Comentário geral <span class="quiet peq">· opcional, vale para a entrega inteira</span></h2></label>
      <textarea id="comentario-geral" rows="3" maxlength="20000" placeholder="Algo que não cabe num item só"
        value={estado.rascunhoGeral} oninput={(e) => (estado.rascunhoGeral = e.currentTarget.value)}
        onchange={(e) => estado.gravarGeral(e.currentTarget.value)}></textarea>
    </section>
    {#if esperam}
      <div class="aviso">
        <Icon name="relogio" />
        <span class="msg"><strong>{esperam === 1 ? "1 item ainda espera você." : `${esperam} itens ainda esperam você.`}</strong> Se enviar agora, eles voltam na próxima sessão.</span>
        <button class="btn sm" onclick={() => estado.proximoPendente()}>Ir ao primeiro</button>
      </div>
    {/if}
    <div class="botoes">
      <button class="btn pri" disabled={estado.enviando} onclick={() => estado.enviar()}><Icon name="enviar" size={15} />Enviar respostas <kbd class="so-largo">Ctrl+Enter</kbd></button>
      <button class="btn ghost" onclick={() => estado.voltarAosItens()}>Voltar aos itens <kbd class="so-largo">Esc</kbd></button>
    </div>
  </section>
</div>

<style>
  .rolagem { flex: 1; min-height: 0; overflow: auto; padding: 28px 32px; }
  :global(.estreito) .rolagem { padding: 18px 16px; }
  :global(.estreito) .so-largo { display: none; }
  .resumo { max-width: 680px; margin: 0 auto; display: flex; flex-direction: column; gap: 20px; }
  .topo { display: flex; flex-direction: column; gap: 6px; }
  h1 { margin: 0; font-size: 1.45rem; font-weight: 600; line-height: 1.3; }
  .topo p { margin: 0; }
  .topo strong { color: var(--ink); font-weight: 600; }
  .contas { display: grid; grid-template-columns: repeat(auto-fit, minmax(110px, 1fr)); gap: 8px; }
  .conta { border: 1px solid var(--line); border-radius: var(--r-card); padding: 10px 12px; background: var(--paper); display: flex; flex-direction: column; }
  .conta b { font-size: 1.45rem; font-weight: 600; line-height: 1.2; }
  .conta span { font-size: 0.82rem; }
  .conta.mud { border-color: var(--ink); }
  .conta.pul { border-style: dashed; border-color: var(--quiet); background: transparent; }
  .conta.fal { border-color: var(--amb-bg); background: var(--amb-bg); color: var(--amb-tx); }
  .bloco { display: flex; flex-direction: column; gap: 8px; }
  h2 { margin: 0; font-size: 0.95rem; font-weight: 600; }
  .cartao { display: flex; flex-direction: column; gap: 2px; text-align: left; padding: 10px 14px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--paper); width: 100%; cursor: pointer; font-family: inherit; }
  .cartao:hover { background: var(--mist); }
  .forte { font-weight: 600; font-size: 0.92rem; }
  .peq { font-size: 0.82rem; }
  .nota { font-size: 0.86rem; line-height: 1.5; overflow-wrap: anywhere; }
  .aviso { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; padding: 12px 14px; border-radius: var(--r-card); background: var(--amb-bg); color: var(--amb-tx); }
  .msg { flex: 1; min-width: 200px; font-size: 0.9rem; line-height: 1.5; }
  .msg strong { font-weight: 600; }
  .botoes { display: flex; gap: 8px; flex-wrap: wrap; padding-top: 4px; }
</style>
