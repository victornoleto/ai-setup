<script lang="ts">
  import TopBar from "./components/TopBar.svelte";
  import Lista from "./components/Lista/Lista.svelte";
  import ItemView from "./components/Item/ItemView.svelte";
  import BarraNavegacao from "./components/Item/BarraNavegacao.svelte";
  import PainelResposta from "./components/Resposta/PainelResposta.svelte";
  import Icon from "./components/Icon.svelte";
  import Resumo from "./components/Resumo.svelte";
  import Enviado from "./components/Enviado.svelte";
  import { api } from "./lib/api";
  import { criarEstado } from "./lib/estado.svelte";
  import { criarAcoes } from "./lib/acoes";
  import { acaoDaTecla } from "./lib/teclado";
  import { abrirGaleria, type Galeria } from "./lib/galeria";
  import Anotador from "./components/Anotacao/Anotador.svelte";
  import Regioes from "./components/Anotacao/Regioes.svelte";
  import { anotador } from "./lib/anotador.svelte";

  const estado = criarEstado(api);
  const acoes = criarAcoes(estado);
  estado.carregar();

  const mq = matchMedia("(max-width: 720px)");
  let estreito = $state(mq.matches);
  mq.addEventListener("change", (e) => (estreito = e.matches));

  let emCampo = $state(false);
  let listaAberta = $state(false);
  let galeria = $state.raw<Galeria | null>(null);
  let palco = $state<HTMLElement>();
  let faixaH = $state(0);

  const ehCampo = (el: Element | null) => !!el?.matches?.("textarea, input:not([type=range]), [contenteditable=true]");

  // Trocar de item tira o foco do campo: senão a próxima tecla (P, J…) vira texto no item seguinte.
  // A seleção pendente de anotação também é do item: some junto.
  $effect(() => {
    estado.atualId;
    if (ehCampo(document.activeElement)) (document.activeElement as HTMLElement).blur();
    anotador.descartar();
  });

  // Destaque dos trechos anotados (lê as anotações do item atual, o pendente e o ativo).
  $effect(() => anotador.repintar());

  // Soltar o ponteiro lê a seleção na hora; selectionchange (teclado, toque) espera a seleção assentar.
  // Timers separados: o selectionchange que chega depois do pointerup não adia a leitura imediata.
  let lerTimer: ReturnType<typeof setTimeout> | undefined;
  const lerAoSoltar = () => setTimeout(() => anotador.lerSelecao());
  const lerAoMudar = () => {
    clearTimeout(lerTimer);
    lerTimer = setTimeout(() => anotador.lerSelecao(), 250);
  };

  // A galeria é do item atual: responder (que leva ao próximo), navegar ou abrir o resumo a fecha.
  $effect(() => {
    estado.atualId;
    estado.tela;
    return () => galeria?.fechar();
  });

  function focarCampo() {
    const campo = [...document.querySelectorAll<HTMLElement>("[data-campo]")].find((el) => el.offsetParent !== null);
    campo?.focus();
  }

  function abrirEvidencia(i: number) {
    const evs = estado.atual?.evidencias;
    if (!evs?.length || !palco) return;
    galeria?.fechar();
    const g = abrirGaleria(evs, i, palco, () => {
      if (galeria === g) galeria = null;
    });
    galeria = g;
  }
  anotador.ligar(estado, abrirEvidencia);

  function onkeydown(ev: KeyboardEvent) {
    if (estado.tela === "enviado" || estado.tela === "carregando" || estado.tela === "falhou") return;
    const acao = acaoDaTecla(ev, {
      emCampo: ehCampo(document.activeElement),
      galeria: galeria !== null,
      resumo: estado.tela === "resumo",
      selecao: !!anotador.pendente && !anotador.editando,
    });
    if (!acao) return;
    // O popover de comentário é dono de Esc e Ctrl+Enter enquanto está aberto.
    if (anotador.editando && (acao === "esc" || acao === "ctrlEnter")) {
      ev.preventDefault();
      if (acao === "esc") anotador.descartar();
      else anotador.criar("comentario", anotador.rascunho);
      return;
    }
    ev.preventDefault();
    if (acao === "comentar") return anotador.comentar();
    if (acao === "riscar") return void anotador.criar("riscar");
    if (acao === "regiao") return void (anotador.desenhando = !anotador.desenhando);
    if (acao === "esc" && (anotador.pendente || anotador.desenhando)) return anotador.descartar();
    if (acao === "esc") {
      // Esc no campo só tira o foco: a galeria segue aberta enquanto você escreve.
      if (ehCampo(document.activeElement)) (document.activeElement as HTMLElement).blur();
      else if (galeria) galeria.fechar();
      else if (listaAberta) listaAberta = false;
      else estado.voltarAosItens();
      return;
    }
    if (acao === "ctrlEnter") {
      if (estado.tela === "resumo") estado.enviar();
      else if (estado.atual?.tipo === "validar") acoes.pedirMudanca();
      else acoes.decidir();
      return;
    }
    if (acao === "slideProximo") return galeria?.proximo();
    if (acao === "slideAnterior") return galeria?.anterior();
    if (typeof acao === "object") return acoes.escolher(acao.opcao);
    switch (acao) {
      case "aprovar":
        return estado.atual?.tipo === "validar" ? acoes.aprovar() : acoes.decidir();
      case "focarCampo":
        return focarCampo();
      case "pular":
        return acoes.pular();
      case "proximo":
        return estado.proximo();
      case "anterior":
        return estado.anterior();
      case "evidencia":
        return abrirEvidencia(0);
      case "resumo":
        return estado.abrirResumo();
    }
  }
</script>

<svelte:document onpointerup={lerAoSoltar} onselectionchange={lerAoMudar} />
<svelte:window {onkeydown} onfocusin={() => (emCampo = ehCampo(document.activeElement))} onfocusout={() => setTimeout(() => (emCampo = ehCampo(document.activeElement)))} />

<div class="raiz" class:estreito style:--faixa-h="{estreito && estado.tela === "itens" ? faixaH : 0}px">
  {#if estado.tela === "carregando"}
    <p class="quiet centro">Carregando…</p>
  {:else if estado.tela === "falhou"}
    <p class="centro" role="alert">Não carregou a sessão: {estado.erro}</p>
  {:else if estado.tela === "enviado"}
    <Enviado respostas={Object.keys(estado.respostas).length} />
  {:else}
    <TopBar {estado} {estreito} />
    <div class="paineis">
      {#if !estreito}
        <aside class="esquerda" aria-label="Lista de itens"><Lista {estado} /></aside>
      {/if}
      <main class="centro-painel">
        {#if estreito}
          <div class="barra-estreita">
            <button class="btn sm" aria-expanded={listaAberta} onclick={() => (listaAberta = !listaAberta)} disabled={estado.tela !== "itens"}>
              <Icon name="menu" size={15} />Item {estado.indice(estado.atualId) + 1} de {estado.itens.length}</button>
            <span class="esp"></span>
            <span class="quiet peq">{estado.progresso.respondidos}/{estado.progresso.total}</span>
          </div>
        {/if}
        {#if estado.tela === "resumo"}
          <Resumo {estado} />
        {:else if estado.tela === "itens" && estado.atual}
          {#key estado.atual.id}
            <ItemView {estado} {acoes} item={estado.atual} {estreito} onabrir={abrirEvidencia} />
          {/key}
          {#if estreito}
            <div class="faixa-medida" bind:clientHeight={faixaH}><PainelResposta {estado} {acoes} item={estado.atual} variante="faixa" /></div>
          {:else}
            <BarraNavegacao onanterior={() => estado.anterior()} onproximo={() => estado.proximo()} tecladoAtivo={!emCampo} />
          {/if}
        {/if}
      </main>
      {#if !estreito && estado.tela === "itens" && estado.atual}
        <PainelResposta {estado} {acoes} item={estado.atual} variante="lateral" />
      {/if}
      <div class="palco-galeria" class:aberta={galeria !== null} bind:this={palco}></div>
      {#if galeria && palco && estado.atual && estado.tela === "itens"}
        {#key galeria}<Regioes {galeria} {palco} item={estado.atual} />{/key}
      {/if}
      {#if estreito && listaAberta}
        <div class="lista-sobre">
          <div class="cab-sobre"><span class="forte">Itens</span>
            <button class="btn ghost sm" onclick={() => (listaAberta = false)} aria-label="Fechar lista"><Icon name="x" size={15} /></button></div>
          <Lista {estado} aoEscolher={() => (listaAberta = false)} />
        </div>
      {/if}
    </div>
    <Anotador />
  {/if}
</div>

<style>
  .raiz { height: 100%; display: flex; flex-direction: column; background: var(--page); }
  .centro { margin: auto; padding: 24px; }
  .paineis { flex: 1; min-height: 0; display: flex; position: relative; }
  .esquerda { width: 288px; flex: none; display: flex; flex-direction: column; min-height: 0; border-right: 1px solid var(--line); background: var(--page); }
  .centro-painel { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--paper); }
  .barra-estreita { flex: none; display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-bottom: 1px solid var(--line); }
  .esp { flex: 1; }
  .peq { font-size: 0.78rem; }
  .lista-sobre { position: absolute; inset: 0; z-index: 20; background: var(--page); display: flex; flex-direction: column; min-height: 0; }
  .cab-sobre { flex: none; display: flex; align-items: center; justify-content: space-between; padding: 8px 8px 8px 14px; border-bottom: 1px solid var(--line); background: var(--paper); }
  .forte { font-weight: 600; }

  /* Palco da galeria: cobre lista + centro e deixa o painel "Sua resposta" (340px) livre.
     Em tela estreita cobre o centro até a faixa de resposta, que fica embaixo. */
  .palco-galeria { position: absolute; inset: 0 340px 0 0; z-index: 15; pointer-events: none; }
  .palco-galeria.aberta { pointer-events: auto; }
  .estreito .palco-galeria { right: 0; bottom: var(--faixa-h, 0px); }
  .faixa-medida { flex: none; }
</style>
