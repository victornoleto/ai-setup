<script lang="ts">
  // Uma anotação no painel (molde: AnnotationPanel do plannotator). Clicar leva ao trecho no documento.
  import Icon from "../Icon.svelte";
  import Conversa from "./Conversa.svelte";
  import { PALAVRA_TIPO, anotador, descreverAlvo } from "../../lib/anotador.svelte";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Anotacao, Bloco } from "../../lib/tipos";

  let { an, estado, blocos }: { an: Anotacao; estado: Estado; blocos: Bloco[] } = $props();
  const n = $derived(estado.numero(an.id));
  const ultima = $derived(an.conversa.at(-1));
  // O texto que o dono pode editar: a mensagem dele desta rodada (o servidor a substitui).
  const minha = $derived(ultima?.de === "dono" && ultima.rodada === estado.rodada ? ultima.texto : "");
  const responde = $derived(ultima?.de === "agente");
  const naoSalvo = $derived(estado.naoSalvo.has(an.id));
  const precisaTexto = $derived(an.tipo === "comentario" || an.tipo === "pergunta");
  // Trecho de prosa em sans; mono só para o que é código ou log.
  const mono = $derived(!!an.linhas || !!an.arquivo || (an.bloco !== null && ["log", "diff"].includes(blocos[an.bloco]?.tipo)));

  let editando = $state(false);
  let texto = $state("");
  let resposta = $state("");
  let gravando = $state(false);

  function editar() {
    texto = minha;
    editando = true;
  }
  async function salvar(valor: string) {
    if (gravando) return;
    gravando = true;
    const ok = await estado.responder(an.id, valor.trim());
    gravando = false;
    if (!ok) return;
    editando = false;
    resposta = "";
  }
  // Ctrl+Enter grava e Esc cancela sem chegar ao teclado da página.
  function teclas(ev: KeyboardEvent, valor: string, cancelar: () => void) {
    if (ev.key === "Enter" && (ev.ctrlKey || ev.metaKey)) {
      ev.preventDefault();
      ev.stopPropagation();
      if (valor.trim() || !precisaTexto) salvar(valor);
    } else if (ev.key === "Escape") {
      ev.stopPropagation();
      cancelar();
    }
  }
</script>

<li class="cartao" class:ativa={anotador.ativa === an.id} class:falhou={naoSalvo} data-anotacao={an.id}
  onmouseenter={() => (anotador.ativa = an.id)} onmouseleave={() => anotador.ativa === an.id && (anotador.ativa = null)}>
  <div class="topo">
    <button class="onde" onclick={() => anotador.focar(an.id)} title="Mostrar no documento">
      <span class="num">{n}</span>
      <Icon name={an.tipo} size={13} />
      <span class="tipo">{PALAVRA_TIPO[an.tipo]}</span>
      <span class="rotulo">· {descreverAlvo(an, blocos)}</span>
    </button>
    {#if !editando}
      {#if !responde}<button class="ic" onclick={editar} aria-label="Editar anotação {n}" title="Editar"><Icon name="lapis" size={14} /></button>{/if}
      <button class="ic" onclick={() => estado.remover(an.id)} aria-label="Remover anotação {n}" title="Remover"><Icon name="lixeira" size={14} /></button>
    {/if}
  </div>
  {#if an.trecho}<blockquote class:riscado={an.tipo === "riscar"} class:mono>{an.trecho}</blockquote>{/if}
  {#if anotador.soltas.has(an.id)}<p class="solta"><Icon name="alerta" size={13} />O trecho não está mais no texto</p>{/if}
  {#if editando}
    <!-- svelte-ignore a11y_autofocus -->
    <textarea rows="3" maxlength="20000" bind:value={texto} autofocus aria-label="Editar o texto da anotação {n}"
      onkeydown={(e) => teclas(e, texto, () => (editando = false))}></textarea>
    <div class="acoes">
      <button class="btn sm ghost" onclick={() => (editando = false)}>Cancelar</button>
      <button class="btn sm pri" disabled={gravando || (precisaTexto && !texto.trim())} onclick={() => salvar(texto)}>Salvar</button>
    </div>
  {:else}
    <Conversa mensagens={an.conversa} />
    {#if naoSalvo}
      <p class="aviso" role="alert"><Icon name="alerta" size={13} /><span>Não salvou.</span>
        <button class="btn sm" disabled={gravando} onclick={() => salvar(minha)}>Tentar de novo</button></p>
    {:else if responde}
      <label class="vh" for="resp-{an.id}">Responder ao agente na anotação {n}</label>
      <textarea id="resp-{an.id}" rows="2" maxlength="20000" placeholder="Responder (reabre o pedido)" bind:value={resposta}
        onkeydown={(e) => teclas(e, resposta, () => e.currentTarget.blur())}></textarea>
      {#if resposta.trim()}
        <div class="acoes">
          <button class="btn sm pri" disabled={gravando} onclick={() => salvar(resposta)}>Responder <kbd>Ctrl+Enter</kbd></button>
        </div>
      {/if}
    {/if}
  {/if}
</li>

<style>
  .cartao { border-radius: var(--r-card); background: var(--paper); box-shadow: var(--card-shadow); padding: 6px 6px 10px 10px; display: flex; flex-direction: column; gap: 6px; transition: box-shadow 180ms ease; }
  .cartao > :global(:not(.topo)) { margin-right: 4px; }
  .cartao.ativa { box-shadow: 0 0 0 2px var(--pri), var(--card-shadow); }
  .cartao.falhou { box-shadow: 0 0 0 1px var(--ink), var(--card-shadow); }
  .topo { display: flex; align-items: center; gap: 2px; min-width: 0; }
  .onde { all: unset; flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; cursor: pointer; font-size: 0.76rem; color: var(--quiet); padding: 3px 0; }
  .onde:hover .rotulo { color: var(--ink); }
  .onde:focus-visible, .ic:focus-visible { outline: 2px solid var(--pri); outline-offset: 2px; border-radius: var(--r-ctl); }
  .ic { all: unset; flex: none; display: grid; place-items: center; width: 26px; height: 26px; border-radius: var(--r-ctl); color: var(--quiet); cursor: pointer; transition: background-color 140ms ease, color 140ms ease; }
  .ic:hover { background: var(--mist); color: var(--ink); }
  .num { flex: none; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; background: var(--pri); color: var(--on-pri); font: 600 0.68rem/18px var(--sans); text-align: center; font-variant-numeric: tabular-nums; }
  .tipo { flex: none; font-weight: 600; color: var(--ink); }
  .rotulo { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; transition: color 140ms ease; }
  blockquote { margin: 0; padding: 1px 0 1px 9px; border-left: 1px solid var(--stripe); font: 400 0.82rem/1.45 var(--sans); color: var(--quiet); white-space: pre-wrap; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  blockquote.mono { font: 400 0.76rem/1.5 var(--mono); }
  blockquote.riscado { text-decoration: line-through; }
  textarea { font-size: 0.86rem; padding: 7px 9px; }
  .acoes { display: flex; justify-content: flex-end; gap: 4px; }
  .acoes .btn { height: 26px; }
  .solta { margin: 0; display: flex; align-items: center; gap: 6px; font-size: 0.76rem; font-weight: 500; color: var(--amb-tx); background: var(--amb-bg); padding: 3px 8px; border-radius: var(--r-ctl); align-self: flex-start; }
  .aviso { margin: 0; display: flex; align-items: center; gap: 6px; font-size: 0.8rem; font-weight: 500; }
  .aviso span { flex: 1; }
  .aviso .btn { height: 26px; }
</style>
