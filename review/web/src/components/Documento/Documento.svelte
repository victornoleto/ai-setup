<script lang="ts">
  // A coluna de leitura: um cartão com o documento inteiro, em rolagem contínua. Diz ao estado qual seção está em
  // leitura (o último ## acima de uma linha a 96 px do topo), atende aos pedidos de rolagem e trata os links.
  import Icon from "../Icon.svelte";
  import Blocos from "./Blocos.svelte";
  import Secao from "./Secao.svelte";
  import { anotador } from "../../lib/anotador.svelte";
  import { plural } from "../../lib/fmt";
  import type { Estado } from "../../lib/estado.svelte";

  let { estado, estreito, onAbrirEvidencia, onAbrirArquivo }: {
    estado: Estado;
    estreito: boolean;
    onAbrirEvidencia: (secao: string, bloco: number) => void;
    onAbrirArquivo: (caminho: string, linha: number | undefined, secao: string) => void;
  } = $props();

  const LINHA = 96;
  let rolagem = $state<HTMLElement>();
  let cartao = $state<HTMLElement>();
  let folga = $state(0);
  let marcas = $state<{ id: string; n: number; topo: number }[]>([]);

  const secoesDom = () => [...(rolagem?.querySelectorAll<HTMLElement>("[data-secao-doc]") ?? [])];

  function emLeitura(): string | null {
    if (!rolagem) return null;
    const limite = rolagem.getBoundingClientRect().top + LINHA;
    let id: string | null = null;
    for (const el of secoesDom()) {
      if (el.getBoundingClientRect().top > limite) break;
      id = el.dataset.secaoDoc!;
    }
    return id ?? estado.secoes[0]?.id ?? null;
  }

  let quadro = 0;
  function aoRolar() {
    cancelAnimationFrame(quadro);
    quadro = requestAnimationFrame(() => {
      const id = emLeitura();
      if (id && id !== estado.atualId) estado.marcarLeitura(id);
    });
  }

  // Pedido de rolagem (sumário, J/K, aprovar): o topo da seção vai para o topo da coluna, sem animação — a tecla
  // repetida chega onde você espera.
  $effect(() => {
    const pedido = estado.rolagem;
    if (!pedido || !rolagem) return;
    secoesDom().find((el) => el.dataset.secaoDoc === pedido.id)?.scrollIntoView({ block: "start", behavior: "instant" });
  });

  // Folga no fim: a última seção precisa conseguir chegar à linha de leitura, por mais curta que seja.
  // Marcas de joinha: o ícone na margem, na altura do trecho.
  function medir() {
    if (!rolagem || !cartao) return;
    const ultima = secoesDom().at(-1);
    folga = ultima ? Math.max(0, rolagem.clientHeight - LINHA - ultima.offsetHeight) : 0;
    const base = cartao.getBoundingClientRect().top;
    marcas = estado.anotacoes.flatMap((a) => {
      const r = a.tipo === "joinha" ? anotador.rangeDa(a)?.getClientRects()[0] : undefined;
      return r ? [{ id: a.id, n: estado.numero(a.id), topo: r.top - base }] : [];
    });
  }
  $effect(() => {
    if (!cartao || !rolagem) return;
    const obs = new ResizeObserver(medir);
    obs.observe(cartao);
    obs.observe(rolagem);
    return () => obs.disconnect();
  });
  $effect(() => {
    estado.anotacoes.length;
    estado.secoes;
    // depois de o anotador registrar os alvos e pintar
    const t = setTimeout(medir);
    return () => clearTimeout(t);
  });

  function seguir(a: HTMLAnchorElement): boolean {
    if (a.classList.contains("link-codigo") && a.dataset.caminho) {
      const secao = a.closest<HTMLElement>("[data-secao-doc]")?.dataset.secaoDoc ?? "inicio";
      const linha = a.dataset.linha ? Number(a.dataset.linha.split("-")[0]) : undefined;
      onAbrirArquivo(a.dataset.caminho, linha, secao);
      return true;
    }
    if (a.classList.contains("link-secao")) {
      estado.ir(a.getAttribute("href")!.slice(1));
      return true;
    }
    return false;
  }
  function aoClicar(ev: MouseEvent) {
    const a = (ev.target as Element).closest?.("a");
    if (a && seguir(a)) ev.preventDefault();
  }
  function aoTeclar(ev: KeyboardEvent) {
    if (ev.key !== "Enter" && ev.key !== " ") return;
    const a = (ev.target as Element).closest?.("a.link-codigo");
    if (a && seguir(a as HTMLAnchorElement)) ev.preventDefault();
  }

  const p = $derived(estado.progresso);
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
<div class="rolagem" bind:this={rolagem} onscroll={aoRolar} data-rolagem-doc>
  <article class="cartao" bind:this={cartao} style:--doc-pad="{estreito ? 16 : 40}px" onclick={aoClicar} onkeydown={aoTeclar}>
    <header class="topo">
      <h1>{estado.titulo}</h1>
      {#if estado.cabecalho.veredito}
        <p class="veredito"><span class="rotulo">Veredito do agente</span>{estado.cabecalho.veredito}</p>
      {/if}
      {#if estado.rodada > 1}
        <p class="rodada quiet">Rodada {estado.rodada}: o que mudou desde o seu envio aparece como "Mudou" ou "Nova" no sumário.</p>
      {/if}
    </header>
    {#if estado.abertura.length}
      <div class="abertura"><Blocos blocos={estado.abertura} secao="inicio" {estado} {onAbrirEvidencia} /></div>
    {/if}
    {#each estado.secoes as s (s.id)}
      <Secao secao={s} {estado} {estreito} {onAbrirEvidencia} />
    {/each}
    <footer class="fim" style:min-height="{folga}px">
      <div class="fecho">
        <p>
          <strong>Fim do documento.</strong>
          {p.faltando ? `${plural(p.faltando, "seção ainda espera", "seções ainda esperam")} você.` : "Todas as seções estão aprovadas."}
        </p>
        <button class="btn" onclick={() => estado.abrirResumo()}>Abrir o resumo <kbd>R</kbd></button>
      </div>
    </footer>
    {#each marcas as m (m.id)}
      <button class="joinha" data-marca-joinha style:top="{m.topo}px" onclick={() => anotador.focar(m.id)}
        onmouseenter={() => (anotador.ativa = m.id)} onmouseleave={() => anotador.ativa === m.id && (anotador.ativa = null)}
        aria-label="Joinha, anotação {m.n}"><Icon name="joinha" size={13} /></button>
    {/each}
  </article>
</div>

<style>
  /* Sem padding em cima: o cabeçalho preso da seção encosta no topo da coluna (o padding ficaria entre os dois). */
  .rolagem { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; padding: 0 24px; }
  :global(.estreito) .rolagem { padding: 0; }
  .cartao {
    position: relative; max-width: 1040px; margin: 20px auto 0; padding: 0 var(--doc-pad); background: var(--paper);
    border-radius: var(--r-xl) var(--r-xl) 0 0; box-shadow: var(--card-shadow); min-height: calc(100% - 20px);
  }
  :global(.estreito) .cartao { border-radius: 0; box-shadow: none; margin-top: 0; min-height: 100%; }
  .topo { padding: 32px 0 20px; display: flex; flex-direction: column; gap: 10px; }
  :global(.estreito) .topo { padding-top: 20px; }
  h1 { margin: 0; font-size: 1.375rem; font-weight: 700; line-height: 1.3; letter-spacing: -0.025em; text-wrap: balance; max-width: 34em; }
  .veredito { margin: 0; display: flex; align-items: baseline; gap: 10px; flex-wrap: wrap; font-size: 0.875rem; line-height: 1.5; }
  .rotulo { font-size: 0.75rem; font-weight: 500; color: var(--quiet); padding: 1px 7px; border-radius: var(--r-ctl); border: 1px solid var(--line); white-space: nowrap; }
  .rodada { margin: 0; font-size: 0.8125rem; }
  .abertura { display: flex; flex-direction: column; gap: 16px; padding-bottom: 24px; }
  .fim { border-top: 1px solid var(--line); }
  .fecho { display: flex; align-items: center; justify-content: space-between; gap: 12px 16px; flex-wrap: wrap; padding: 20px 0 28px; }
  .fecho p { margin: 0; font-size: 0.875rem; color: var(--quiet); }
  .fecho strong { color: var(--ink); font-weight: 600; }
  .joinha {
    position: absolute; left: calc(var(--doc-pad) - 30px); width: 22px; height: 22px; margin-top: -1px; padding: 0; border: 0; border-radius: 11px;
    display: grid; place-items: center; background: var(--sel); color: var(--ink); cursor: pointer; transition: background-color 140ms ease, color 140ms ease;
  }
  .joinha:hover { background: var(--pri); color: var(--on-pri); }
  :global(.estreito) .joinha { left: -3px; width: 18px; height: 18px; }
</style>
