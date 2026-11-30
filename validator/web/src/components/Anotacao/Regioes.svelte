<script lang="ts">
  // Regiões anotadas sobre a imagem aberta na galeria (molde: ImageRegions do plannotator).
  // A camada segue a imagem (zoom e arrasto do Fancybox) num laço de quadros enquanto a galeria está aberta.
  // Em modo desenho (G ou botão), arrastar um retângulo abre o comentário daquela região.
  import { onDestroy } from "svelte";
  import Icon from "../Icon.svelte";
  import { anotador } from "../../lib/anotador.svelte";
  import type { Galeria } from "../../lib/galeria";
  import type { Item } from "../../lib/tipos";

  let { galeria, palco, item }: { galeria: Galeria; palco: HTMLElement; item: Item } = $props();

  let caixa = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  let indice = $state(-1);
  let botao = $state({ x: 8, y: 56 });
  let arrasto = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);

  let quadro = requestAnimationFrame(function seguir() {
    indice = galeria.indice();
    const img = palco.querySelector<HTMLImageElement>(".fancybox__slide.is-selected img.f-panzoom__content:not(.is-clone)");
    const r = img?.getBoundingClientRect();
    const ok = r && r.width > 4 && item.evidencias?.[indice]?.tipo === "imagem";
    const nova = ok ? { x: r.left, y: r.top, w: r.width, h: r.height } : null;
    if (JSON.stringify(nova) !== JSON.stringify(caixa)) caixa = nova;
    // O botão mora na barra da galeria, ao lado do contador: sobre a imagem ele escondia o canto do print.
    const c = palco.querySelector(".f-counter")?.getBoundingClientRect();
    const b = c ? { x: c.right + 8, y: c.top + (c.height - 30) / 2 } : { x: 8, y: 56 };
    if (b.x !== botao.x || b.y !== botao.y) botao = b;
    quadro = requestAnimationFrame(seguir);
  });
  onDestroy(() => {
    cancelAnimationFrame(quadro);
    anotador.desenhando = false;
  });

  const alvo = $derived(`evidencia:${indice}`);
  const regioes = $derived(
    anotador.estado?.atualId
      ? anotador.estado.anotacoesDe(anotador.estado.atualId).map((a, n) => ({ a, n: n + 1 })).filter(({ a }) => a.alvo === alvo && a.regiao)
      : [],
  );
  const pendente = $derived(anotador.pendente?.alvo === alvo ? anotador.pendente.regiao : undefined);

  const frac = (v: number, max: number) => Math.min(1, Math.max(0, v / max));

  function inicio(ev: PointerEvent) {
    if (!anotador.desenhando || !caixa) return;
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    const x = frac(ev.clientX - caixa.x, caixa.w);
    const y = frac(ev.clientY - caixa.y, caixa.h);
    arrasto = { x0: x, y0: y, x1: x, y1: y };
  }
  function mover(ev: PointerEvent) {
    if (!arrasto || !caixa) return;
    arrasto = { ...arrasto, x1: frac(ev.clientX - caixa.x, caixa.w), y1: frac(ev.clientY - caixa.y, caixa.h) };
  }
  function fim() {
    if (!arrasto || !caixa) return;
    const { x0, y0, x1, y1 } = arrasto;
    arrasto = null;
    const regiao = { x: Math.min(x0, x1), y: Math.min(y0, y1), w: Math.abs(x1 - x0), h: Math.abs(y1 - y0) };
    if (regiao.w < 0.01 || regiao.h < 0.01) return;
    const legenda = item.evidencias?.[indice]?.legenda;
    anotador.desenhando = false;
    anotador.pendente = {
      alvo,
      regiao,
      trecho: legenda ? `Região em ${legenda}` : undefined,
      rect: { x: caixa.x + regiao.x * caixa.w, y: caixa.y + regiao.y * caixa.h, w: regiao.w * caixa.w, h: regiao.h * caixa.h },
    };
    anotador.editando = true;
  }

  const estilo = (r: { x: number; y: number; w: number; h: number }) =>
    `left:${r.x * 100}%;top:${r.y * 100}%;width:${r.w * 100}%;height:${r.h * 100}%`;
</script>

{#if caixa}
  <div class="camada" class:desenhando={anotador.desenhando} data-regiao-camada
    style:left="{caixa.x}px" style:top="{caixa.y}px" style:width="{caixa.w}px" style:height="{caixa.h}px"
    onpointerdown={inicio} onpointermove={mover} onpointerup={fim} role="presentation">
    {#each regioes as { a, n } (a.id)}
      <div class="reg" class:ativa={anotador.ativa === a.id} style={estilo(a.regiao!)}><span class="num">{n}</span></div>
    {/each}
    {#if pendente}<div class="reg nova" style={estilo(pendente)}></div>{/if}
    {#if arrasto}
      <div class="reg nova" style={estilo({ x: Math.min(arrasto.x0, arrasto.x1), y: Math.min(arrasto.y0, arrasto.y1), w: Math.abs(arrasto.x1 - arrasto.x0), h: Math.abs(arrasto.y1 - arrasto.y0) })}></div>
    {/if}
  </div>
  <button class="btn sm modo" class:on={anotador.desenhando} aria-pressed={anotador.desenhando}
    aria-label={anotador.desenhando ? "Arraste sobre a imagem" : "Marcar região"}
    style:left="{botao.x}px" style:top="{botao.y}px"
    onclick={() => (anotador.desenhando = !anotador.desenhando)}>
    <Icon name="regiao" size={14} /><span class="rot">{anotador.desenhando ? "Arraste sobre a imagem" : "Marcar região"} <kbd>G</kbd></span></button>
{/if}

<style>
  .camada { position: fixed; z-index: 30; pointer-events: none; }
  .camada.desenhando { pointer-events: auto; cursor: crosshair; touch-action: none; }
  /* Região: borda dupla (clara e escura) para ler em qualquer imagem; número sempre visível. */
  .reg { position: absolute; border: 2px solid var(--pri); box-shadow: 0 0 0 1px var(--paper), inset 0 0 0 1px var(--paper); background: var(--pri-soft); border-radius: 3px; }
  .reg.nova { border-style: dashed; }
  .reg.ativa { background: color-mix(in oklch, var(--pri) 30%, transparent); }
  .num { position: absolute; top: -10px; left: -10px; min-width: 20px; height: 20px; padding: 0 5px; border-radius: 999px; background: var(--pri); color: var(--on-pri); font: 600 0.7rem/20px var(--sans); text-align: center; box-shadow: 0 0 0 2px var(--paper); }
  .modo { position: fixed; z-index: 31; box-shadow: var(--card-shadow); }
  .modo.on { background: var(--pri); color: var(--on-pri); border-color: var(--pri); }
  /* Estreito: só o ícone, para caber entre o contador e os botões do meio da barra. */
  @media (max-width: 640px) { .rot { display: none; } }
  .modo.on kbd { color: inherit; background: transparent; border-color: transparent; }
</style>
