<script lang="ts">
  // Carrega a sessão, escolhe largo ou estreito e roteia o teclado. Três colunas: sumário, leitura, anotações.
  import TopBar from "./components/TopBar.svelte";
  import Sumario from "./components/Sumario/Sumario.svelte";
  import Documento from "./components/Documento/Documento.svelte";
  import Painel from "./components/Painel/Painel.svelte";
  import Icon from "./components/Icon.svelte";
  import Resumo from "./components/Resumo.svelte";
  import Enviado from "./components/Enviado.svelte";
  import Anotador from "./components/Anotacao/Anotador.svelte";
  import Regioes from "./components/Anotacao/Regioes.svelte";
  import { api } from "./lib/api";
  import { anotador } from "./lib/anotador.svelte";
  import { criarEstado } from "./lib/estado.svelte";
  import { plural } from "./lib/fmt";
  import { abrirGaleria, evidenciasDe, type Galeria } from "./lib/galeria";
  import { acaoDaTecla } from "./lib/teclado";

  const estado = criarEstado(api);
  estado.carregar();

  const mq = matchMedia("(max-width: 720px)");
  let estreito = $state(mq.matches);
  mq.addEventListener("change", (e) => (estreito = e.matches));

  let emCampo = $state(false);
  // Tela estreita: o sumário e as anotações abrem por cima da leitura.
  let sobre = $state<"sumario" | "painel" | null>(null);
  let galeria = $state.raw<Galeria | null>(null);
  let palco = $state<HTMLElement>();
  let faixaH = $state(0);

  const ehCampo = (el: Element | null) => !!el?.matches?.("textarea, input:not([type=range]):not([type=checkbox]), [contenteditable=true]");
  const blocosDe = (secao: string) => (secao === "inicio" ? estado.abertura : (estado.secoes[estado.indice(secao)]?.blocos ?? []));

  // Destaque dos trechos anotados (lê as anotações, o pendente e o ativo).
  $effect(() => anotador.repintar());

  // Soltar o ponteiro lê a seleção na hora; selectionchange (teclado, toque) espera a seleção assentar.
  // Timers separados: o selectionchange que chega depois do pointerup não adia a leitura imediata.
  let lerTimer: ReturnType<typeof setTimeout> | undefined;
  const lerAoSoltar = () => setTimeout(() => anotador.lerSelecao());
  const lerAoMudar = () => {
    clearTimeout(lerTimer);
    lerTimer = setTimeout(() => anotador.lerSelecao(), 250);
  };

  // A galeria é da leitura: abrir o resumo ou enviar a fecha.
  $effect(() => {
    estado.tela;
    return () => galeria?.fechar();
  });
  $effect(() => {
    if (!estreito) sobre = null;
  });

  function abrirEvidencia(secao: string, bloco: number) {
    const evs = evidenciasDe(blocosDe(secao));
    if (!evs.length || !palco) return;
    galeria?.fechar();
    // quem tinha o foco o recebe de volta ao fechar
    const antes = document.activeElement as HTMLElement | null;
    const g = abrirGaleria(secao, evs, bloco, palco, () => {
      if (galeria !== g) return;
      galeria = null;
      if (antes?.isConnected) antes.focus();
    });
    galeria = g;
    sobre = null;
  }
  // O modal do arquivo entra aqui (o link de código já chega com o caminho, a linha e a seção).
  function abrirArquivo(_caminho: string, _linha: number | undefined, _secao: string) {}
  anotador.ligar(estado, abrirEvidencia, abrirArquivo);

  function esc() {
    if (anotador.pendente || anotador.desenhando || anotador.aviso) return anotador.descartar();
    // Esc no campo só tira o foco: a galeria segue aberta enquanto você escreve.
    const ativo = document.activeElement;
    if (ehCampo(ativo)) return (ativo as HTMLElement).blur();
    if (galeria) return galeria.fechar();
    if (sobre) return void (sobre = null);
    estado.voltar();
  }

  function onkeydown(ev: KeyboardEvent) {
    if (estado.tela !== "documento" && estado.tela !== "resumo") return;
    const acao = acaoDaTecla(ev, {
      emCampo: ehCampo(document.activeElement),
      galeria: galeria !== null,
      modal: false,
      resumo: estado.tela === "resumo",
      selecao: !!anotador.pendente && !anotador.editando,
    });
    if (!acao) return;
    ev.preventDefault();
    // O popover de texto é dono de Esc e Ctrl+Enter enquanto está aberto.
    if (anotador.editando && acao === "esc") return anotador.descartar();
    if (anotador.editando && acao === "ctrlEnter") return void anotador.criar(anotador.editando, anotador.rascunho);
    switch (acao) {
      case "comentar":
        return anotador.comentar("comentario");
      case "perguntar":
        return anotador.comentar("pergunta");
      case "riscar":
        return void anotador.criar("riscar");
      case "joinha":
        return void anotador.criar("joinha");
      case "regiao":
        return void (anotador.desenhando = !anotador.desenhando);
      case "esc":
        return esc();
      case "ctrlEnter":
        if (estado.tela === "resumo") return void estado.enviar();
        // no campo: sair dele grava (o campo salva ao perder o foco)
        if (ehCampo(document.activeElement)) (document.activeElement as HTMLElement).blur();
        return;
      case "slideProximo":
        return galeria?.proximo();
      case "slideAnterior":
        return galeria?.anterior();
      case "aprovar":
        return void (estado.atualId && estado.aprovar(estado.atualId));
      case "proxima":
        return estado.proxima();
      case "anterior":
        return estado.anterior();
      case "evidencia": {
        const primeira = estado.atual && evidenciasDe(estado.atual.blocos)[0];
        return primeira && estado.atualId ? abrirEvidencia(estado.atualId, primeira.indice) : undefined;
      }
      case "resumo":
        return estado.abrirResumo();
    }
  }

  const lendo = $derived(estado.tela === "documento");
  const nAnot = $derived(estado.anotacoes.length);
</script>

<svelte:document onpointerup={lerAoSoltar} onselectionchange={lerAoMudar} />
<svelte:window {onkeydown} onfocusin={() => (emCampo = ehCampo(document.activeElement))} onfocusout={() => setTimeout(() => (emCampo = ehCampo(document.activeElement)))} />

<div class="raiz" class:estreito style:--faixa-h="{estreito && lendo ? faixaH : 0}px">
  {#if estado.tela === "carregando"}
    <p class="quiet centro">Carregando…</p>
  {:else if estado.tela === "falhou"}
    <p class="centro" role="alert">Não carregou a sessão: {estado.erro}</p>
  {:else if estado.tela === "enviado"}
    <Enviado {estado} />
  {:else}
    <TopBar {estado} {estreito} />
    <div class="colunas">
      {#if !estreito}
        <aside class="sumario" aria-label="Sumário"><Sumario {estado} tecladoAtivo={lendo && !emCampo} /></aside>
      {/if}
      <main class="leitura">
        {#if estreito}
          <div class="barra-estreita">
            <button class="btn sm" aria-expanded={sobre === "sumario"} onclick={() => (sobre = "sumario")} disabled={!lendo}>
              <Icon name="menu" size={15} />Seção {estado.indice(estado.atualId) + 1} de {estado.secoes.length}</button>
            <span class="titulo-atual quiet">{estado.atual?.titulo ?? ""}</span>
          </div>
        {/if}
        <div class="doc" inert={!lendo}>
          <Documento {estado} {estreito} onAbrirEvidencia={abrirEvidencia} onAbrirArquivo={abrirArquivo} />
        </div>
        {#if estreito && lendo}
          <div class="faixa" bind:clientHeight={faixaH}>
            <span class="quiet">{nAnot ? plural(nAnot, "anotação", "anotações") : "Sem anotações"}</span>
            <button class="btn sm" aria-expanded={sobre === "painel"} onclick={() => (sobre = "painel")}>
              <Icon name="comentario" size={14} />{nAnot ? "Ver" : "Comentário geral"}</button>
          </div>
        {/if}
        {#if estado.tela === "resumo"}
          <div class="sobre-leitura"><Resumo {estado} /></div>
        {/if}
      </main>
      {#if !estreito}
        <aside class="painel" aria-label="Anotações"><Painel {estado} /></aside>
      {/if}
      <div class="palco-galeria" class:aberta={galeria !== null} bind:this={palco}></div>
      {#if galeria && palco && lendo}
        {#key galeria}<Regioes {galeria} {palco} secao={galeria.secao} blocos={blocosDe(galeria.secao)} />{/key}
      {/if}
      {#if estreito && sobre}
        <div class="por-cima" role="dialog" aria-label={sobre === "sumario" ? "Sumário" : "Anotações"}>
          <div class="cab-sobre">
            <span class="forte">{sobre === "sumario" ? "Sumário" : "Anotações"}</span>
            <button class="btn ghost sm" onclick={() => (sobre = null)} aria-label="Fechar"><Icon name="x" size={15} /></button>
          </div>
          {#if sobre === "sumario"}
            <Sumario {estado} aoEscolher={() => (sobre = null)} />
          {:else}
            <Painel {estado} semTitulo />
          {/if}
        </div>
      {/if}
    </div>
    <Anotador />
  {/if}
</div>

<style>
  .raiz { height: 100%; display: flex; flex-direction: column; background: var(--page); }
  .centro { margin: auto; padding: 24px; }
  .colunas { flex: 1; min-height: 0; display: flex; position: relative; }
  .sumario { width: 248px; flex: none; display: flex; flex-direction: column; min-height: 0; border-right: 1px solid var(--line); }
  .painel { width: 320px; flex: none; display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--line); }
  .leitura { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; position: relative; }
  .doc { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .sobre-leitura { position: absolute; inset: 0; z-index: 10; display: flex; flex-direction: column; background: var(--page); }
  .barra-estreita { flex: none; display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-bottom: 1px solid var(--line); background: var(--paper); }
  .titulo-atual { min-width: 0; font-size: 0.78rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .faixa { flex: none; display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 8px 10px 8px 14px; border-top: 1px solid var(--line); background: var(--paper); font-size: 0.8125rem; }
  .por-cima { position: absolute; inset: 0; z-index: 20; background: var(--page); display: flex; flex-direction: column; min-height: 0; }
  .cab-sobre { flex: none; display: flex; align-items: center; justify-content: space-between; padding: 8px 8px 8px 14px; border-bottom: 1px solid var(--line); background: var(--paper); }
  .forte { font-weight: 600; }

  /* Palco da galeria e do modal do arquivo: cobre sumário + leitura e deixa as anotações (320px) livres.
     Em tela estreita cobre a leitura até a faixa de anotações, que fica embaixo. */
  .palco-galeria { position: absolute; inset: 0 320px 0 0; z-index: 15; pointer-events: none; }
  .palco-galeria.aberta { pointer-events: auto; }
  .estreito .palco-galeria { right: 0; bottom: var(--faixa-h, 0px); }
</style>
