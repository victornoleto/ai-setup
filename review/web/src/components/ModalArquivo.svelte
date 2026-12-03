<script lang="ts">
  // O arquivo de um link de código, no palco que cobre sumário e leitura: as anotações seguem à vista e editáveis.
  // Mostra o diff do arquivo neste alvo, rolado até a linha do link, com anotação por linha e por arquivo.
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";
  import Diff from "./Documento/Diff.svelte";
  import { ErroApi, api } from "../lib/api";
  import type { Estado } from "../lib/estado.svelte";
  import type { Hunk } from "../lib/tipos";

  let { estado, caminho, linha, secao, onFechar, onTrocar }: {
    estado: Estado;
    caminho: string;
    linha?: number;
    /** a seção do link que abriu o arquivo: as anotações feitas aqui ficam nela */
    secao: string;
    onFechar: () => void;
    onTrocar: (passo: 1 | -1) => void;
  } = $props();

  let situacao = $state<"carregando" | "pronto" | "fora" | "erro">("carregando");
  let hunks = $state<Hunk[]>([]);
  let erro = $state("");
  let caixa = $state<HTMLElement>();
  let corpo = $state<HTMLElement>();
  let texto = $state("");
  let gravando = $state(false);

  const i = $derived(estado.arquivos.findIndex((a) => a.caminho === caminho));
  const info = $derived(estado.arquivos[i]);
  const corte = $derived(caminho.lastIndexOf("/") + 1);
  // vscode://file/<caminho absoluto>:<linha> (sem a barra inicial repetida)
  const editor = $derived(
    estado.cabecalho.repositorio
      ? `vscode://file/${encodeURI(`${estado.cabecalho.repositorio.replace(/^\/+|\/+$/g, "")}/${caminho}`)}:${linha ?? 1}`
      : null,
  );

  // O link pode apontar para uma linha que o alvo não tocou: o diff só traz o que mudou.
  const linhaFora = $derived(
    situacao === "pronto" && linha !== undefined && !hunks.some((h) => h.linhas.some((l) => l.novo === linha)),
  );

  $effect(() => {
    const [c, l] = [caminho, linha];
    let vivo = true;
    situacao = "carregando";
    api.arquivo(c).then(
      async (r) => {
        if (!vivo) return;
        hunks = r.hunks;
        situacao = "pronto";
        await tick();
        const alvo = corpo?.querySelector(l ? '[data-alvo-linha="true"]' : "tr");
        alvo?.scrollIntoView({ block: l ? "center" : "start" });
      },
      (e) => {
        if (!vivo) return;
        erro = e instanceof Error ? e.message : String(e);
        situacao = e instanceof ErroApi && e.status === 404 ? "fora" : "erro";
      },
    );
    return () => {
      vivo = false;
    };
  });

  // Ao abrir, o foco vem para o modal: o teclado (←, →, Esc) e o leitor de tela passam a falar dele.
  $effect(() => caixa?.focus());

  async function comentar() {
    const t = texto.trim();
    if (!t || gravando) return;
    gravando = true;
    // se não gravar, a anotação fica no painel como "não salva", com o texto: o campo pode esvaziar
    await estado.anotar({ tipo: "comentario", secao, bloco: null, arquivo: caminho, texto: t });
    gravando = false;
    texto = "";
  }
</script>

<div class="modal" role="dialog" aria-label="Arquivo {caminho}" tabindex="-1" bind:this={caixa}>
  <header class="cab">
    <Icon name="arquivo" size={15} />
    <span class="caminho" title={caminho}><span class="quiet">{caminho.slice(0, corte)}</span><span class="nome">{caminho.slice(corte)}</span></span>
    {#if info}<span class="conta">+{info.adicoes} −{info.remocoes}</span>{/if}
    <span class="esp"></span>
    {#if estado.arquivos.length}
      <span class="quiet pos">{i >= 0 ? `${i + 1} de ${estado.arquivos.length}` : "fora do patch"}</span>
      <span class="nav">
        <button class="btn ghost sm" onclick={() => onTrocar(-1)} aria-label="Arquivo anterior (←)" title="Arquivo anterior (←)"><Icon name="esq" size={15} /></button>
        <button class="btn ghost sm" onclick={() => onTrocar(1)} aria-label="Próximo arquivo (→)" title="Próximo arquivo (→)"><Icon name="dir" size={15} /></button>
      </span>
    {/if}
    {#if editor}<a class="btn sm" href={editor}><Icon name="externo" size={13} />Abrir no editor</a>{/if}
    <button class="btn ghost sm" onclick={onFechar} aria-label="Fechar (Esc)" title="Fechar (Esc)"><Icon name="x" size={15} /></button>
  </header>
  {#if linhaFora}
    <p class="fora" role="note"><Icon name="alerta" size={13} />
      <span>A linha {linha} não mudou neste alvo: abaixo, o que mudou no arquivo.{editor ? " Abra no editor para vê-la." : ""}</span></p>
  {/if}
  <div class="corpo" bind:this={corpo}>
    {#if situacao === "carregando"}
      <p class="quiet nota">Carregando…</p>
    {:else if situacao === "fora"}
      <div class="vazio">
        <strong>Sem alteração neste alvo</strong>
        <p class="quiet">O link aponta para um arquivo que esta entrega não mudou.{editor ? " Abra no editor para ler o código." : ""}</p>
      </div>
    {:else if situacao === "erro"}
      <p class="nota" role="alert">Não carregou o arquivo: {erro}</p>
    {:else}
      <Diff arquivos={[{ arquivo: caminho, hunks }]} {secao} bloco={null} arquivo={caminho} linhaAlvo={linha} cheio semCabecalho />
    {/if}
  </div>
  <footer class="pe">
    <label class="vh" for="comentario-arquivo">Comentário sobre este arquivo</label>
    <textarea id="comentario-arquivo" rows="2" maxlength="20000" placeholder="Comentário sobre este arquivo" bind:value={texto}
      onkeydown={(e) => {
        if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); e.stopPropagation(); comentar(); }
      }}></textarea>
    <button class="btn sm pri" disabled={!texto.trim() || gravando} onclick={comentar}><Icon name="comentario" size={14} />Comentar o arquivo <kbd>Ctrl+Enter</kbd></button>
  </footer>
</div>

<style>
  .modal { position: absolute; inset: 0; display: flex; flex-direction: column; min-height: 0; background: var(--page); animation: entrar 180ms cubic-bezier(0.2, 0.8, 0.2, 1); }
  .modal:focus { outline: none; }
  .fora { flex: none; margin: 0; display: flex; align-items: center; gap: 8px; padding: 7px 16px; font-size: 0.8125rem; font-weight: 500; color: var(--amb-tx); background: var(--amb-bg); }
  @keyframes entrar { from { opacity: 0; transform: translateY(6px); } }
  .cab { flex: none; display: flex; align-items: center; gap: 8px; min-height: 48px; padding: 6px 8px 6px 14px; border-bottom: 1px solid var(--line); background: var(--paper); flex-wrap: wrap; }
  .caminho { min-width: 0; flex: 0 1 auto; font: 400 0.8125rem var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; text-align: left; }
  .caminho > * { direction: ltr; unicode-bidi: embed; }
  .nome { font-weight: 600; }
  .conta { flex: none; font: 500 0.75rem var(--mono); white-space: nowrap; padding: 1px 6px; border-radius: var(--r-ctl); background: var(--mist); }
  .esp { flex: 1; }
  .pos { flex: none; font-size: 0.78rem; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .nav { display: inline-flex; }
  .corpo { flex: 1; min-height: 0; overflow: auto; background: var(--page); }
  .nota { margin: 0; padding: 16px; font-size: 0.875rem; }
  .vazio { max-width: 46ch; margin: 12vh auto 0; padding: 0 16px; text-align: center; display: flex; flex-direction: column; gap: 6px; }
  .vazio strong { font-size: 1rem; font-weight: 600; }
  .vazio p { margin: 0; font-size: 0.875rem; line-height: 1.55; }
  .pe { flex: none; display: flex; align-items: flex-end; gap: 8px; padding: 10px 12px; border-top: 1px solid var(--line); background: var(--paper); }
  .pe textarea { font-size: 0.875rem; padding: 7px 10px; resize: none; }
  .pe .btn { flex: none; height: 36px; }
  :global(.estreito) .pe { flex-direction: column; align-items: stretch; }
  :global(.estreito) .pe kbd, :global(.estreito) .pos { display: none; }
</style>
