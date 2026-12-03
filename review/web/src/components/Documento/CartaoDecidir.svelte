<script lang="ts">
  // A decisão dentro do texto: escolher grava na hora; o campo aceita outra resposta ou um comentário.
  import Icon from "../Icon.svelte";
  import { md } from "../../lib/md";
  import type { Estado } from "../../lib/estado.svelte";
  import type { BlocoDecidir } from "../../lib/tipos";

  let { bloco, estado }: { bloco: BlocoDecidir; estado: Estado } = $props();
  const decisao = $derived(estado.decisoes[bloco.id]);
  const escolhida = $derived(bloco.opcoes.find((o) => o.id === decisao?.opcao));
  let rascunho = $state<string | null>(null);
  const texto = $derived(rascunho ?? decisao?.texto ?? "");

  async function gravar(opcao: string | null) {
    const t = texto.trim();
    if (opcao === null && !t) {
      if (decisao) await estado.desfazerDecisao(bloco.id);
    } else {
      await estado.decidir(bloco.id, { ...(opcao ? { opcao } : {}), ...(t ? { texto: t } : {}) });
    }
    rascunho = null;
  }
  async function desfazer() {
    await estado.desfazerDecisao(bloco.id);
    rascunho = null;
  }
</script>

<section class="cartao" data-decisao={bloco.id} aria-labelledby="dec-{bloco.id}">
  <div class="cab">
    <h3 id="dec-{bloco.id}">{bloco.pergunta}</h3>
    {#if decisao}
      <span class="estado dec"><Icon name="check" size={13} traco={2.25} />Decidido</span>
    {:else}
      <span class="estado esp"><Icon name="relogio" size={13} traco={2.25} />Espera você</span>
    {/if}
  </div>
  {#if bloco.contexto}<div class="md ctx quiet">{@html md(bloco.contexto)}</div>{/if}
  <div role="radiogroup" aria-labelledby="dec-{bloco.id}" class="ops">
    {#each bloco.opcoes as o (o.id)}
      {@const sel = o.id === decisao?.opcao}
      <button class="op" class:sel role="radio" aria-checked={sel ? "true" : "false"} onclick={() => gravar(o.id)}>
        <span class="bola" aria-hidden="true">{#if sel}<span></span>{/if}</span>
        <span class="txt">
          <span class="rot">{o.rotulo}{#if o.recomendada}<span class="rec">Recomendada</span>{/if}</span>
          {#if o.detalhe}<span class="quiet det">{o.detalhe}</span>{/if}
        </span>
      </button>
    {/each}
  </div>
  <label class="vh" for="dec-texto-{bloco.id}">Outra resposta ou comentário: {bloco.pergunta}</label>
  <textarea id="dec-texto-{bloco.id}" rows="2" maxlength="20000" placeholder="Outra resposta ou um comentário (opcional)"
    value={texto} oninput={(e) => (rascunho = e.currentTarget.value)}
    onchange={() => gravar(decisao?.opcao ?? null)}
    onkeydown={(e) => {
      if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); e.stopPropagation(); e.currentTarget.blur(); }
    }}></textarea>
  <div class="pe quiet">
    <span>{decisao ? (escolhida ? `Sua escolha: ${escolhida.rotulo}` : "Você respondeu por escrito") : "Escolha uma opção ou escreva a resposta. Grava na hora."}</span>
    {#if decisao}<button class="btn ghost sm" onclick={desfazer}><Icon name="desfazer" size={13} />Desfazer</button>{/if}
  </div>
</section>

<style>
  .cartao { border-radius: var(--r-card); background: var(--page); box-shadow: var(--card-shadow); padding: 14px; display: flex; flex-direction: column; gap: 10px; }
  .cab { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  h3 { margin: 0; font-size: 1rem; font-weight: 600; line-height: 1.4; letter-spacing: -0.01em; }
  .estado { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 7px; border-radius: var(--r-ctl); font-size: 0.75rem; font-weight: 500; white-space: nowrap; flex: none; }
  .estado.esp { background: var(--amb-bg); color: var(--amb-tx); }
  .estado.dec { background: var(--pri); color: var(--on-pri); }
  .ctx { font-size: 0.875rem; line-height: 1.55; max-width: 80ch; }
  .ops { display: flex; flex-direction: column; gap: 6px; }
  .op {
    display: flex; align-items: flex-start; gap: 12px; padding: 10px 12px; border-radius: var(--r-base); background: var(--paper);
    border: 1px solid var(--line); cursor: pointer; text-align: left; width: 100%; font-family: inherit; color: inherit;
    transition: background-color 140ms ease, border-color 140ms ease;
  }
  .op:hover { background: var(--mist); }
  .op.sel { background: var(--pri-soft); border-color: var(--pri); }
  .bola { width: 18px; height: 18px; margin-top: 2px; border-radius: 9px; border: 1.5px solid var(--ink); display: flex; align-items: center; justify-content: center; flex: none; }
  .bola span { width: 8px; height: 8px; border-radius: 4px; background: var(--pri); }
  .op.sel .bola { border-color: var(--pri); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .rot { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-weight: 500; font-size: 0.9375rem; line-height: 1.45; }
  .rec { display: inline-flex; align-items: center; height: 20px; padding: 0 7px; border-radius: var(--r-ctl); font-size: 0.72rem; font-weight: 500; border: 1px solid var(--ink); }
  .det { font-size: 0.84rem; line-height: 1.45; }
  textarea { font-size: 0.875rem; }
  .pe { display: flex; justify-content: space-between; align-items: center; gap: 8px; min-height: 30px; font-size: 0.78rem; }
</style>
