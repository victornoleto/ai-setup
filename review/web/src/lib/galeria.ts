// Galeria de evidências no Fancybox, montada dentro de um "palco" que cobre sumário + leitura: o painel de anotações
// fica visível e editável enquanto a evidência está ampliada. O teclado é do App (keyboard: false aqui), para Esc
// dentro do campo de texto não fechar a galeria.
import { Fancybox } from "@fancyapps/ui/dist/fancybox/fancybox.js";
import { pt_BR } from "@fancyapps/ui/dist/fancybox/l10n/pt_BR.js";
import { mount, unmount } from "svelte";
import SlideEvidencia from "../components/SlideEvidencia.svelte";
import type { Bloco } from "./tipos";

export type BlocoEvidencia = Exclude<Bloco, { tipo: "md" } | { tipo: "decidir" }>;
/** Uma evidência da seção e o índice do bloco dela (o que a anotação cita). */
export type Slide = { bloco: BlocoEvidencia; indice: number };
export type Galeria = { secao: string; proximo(): void; anterior(): void; fechar(): void; bloco(): number };

export const TIPO_EVIDENCIA: Record<BlocoEvidencia["tipo"], string> = {
  imagem: "imagem", antes_depois: "antes × depois", video: "vídeo", log: "log", diff: "diff",
};
const NOME: Record<BlocoEvidencia["tipo"], string> = { imagem: "Imagem", antes_depois: "Antes × depois", video: "Vídeo", log: "Log", diff: "Diff" };

export const legendaDe = (b: BlocoEvidencia) => b.legenda || NOME[b.tipo];
export const evidenciasDe = (blocos: Bloco[]): Slide[] =>
  blocos.flatMap((bloco, indice) => (bloco.tipo === "md" || bloco.tipo === "decidir" ? [] : [{ bloco, indice }]));

/** Abre a galeria da seção no slide do bloco `inicial`. */
export function abrirGaleria(secao: string, evidencias: Slide[], inicial: number, palco: HTMLElement, aoFechar: () => void): Galeria {
  const montados: ReturnType<typeof mount>[] = [];
  const slides = evidencias.map(({ bloco, indice }) => {
    const caption = legendaDe(bloco);
    if (bloco.tipo === "imagem") return { src: `/${bloco.arquivo}`, type: "image", caption, alt: caption };
    if (bloco.tipo === "video") return { src: `/${bloco.arquivo}`, type: "html5video", caption };
    const div = document.createElement("div");
    div.className = "slide-html";
    montados.push(mount(SlideEvidencia, { target: div, props: { bloco, legenda: caption, secao, indice } }));
    return { html: div, caption };
  });

  Fancybox.show(slides, {
    parentEl: palco,
    startIndex: Math.max(0, evidencias.findIndex((e) => e.indice === inicial)),
    keyboard: false as never,
    modal: false, // dialog não modal: o resto da página (painel de anotações) segue interativo
    placeFocusBack: false,
    hideScrollbar: false,
    dragToClose: false,
    closeExisting: true,
    backdropClick: false,
    zoomEffect: false,
    l10n: { ...pt_BR, CLOSE: "Fechar (Esc)", NEXT: "Próxima evidência", PREV: "Evidência anterior" },
    Carousel: {
      Toolbar: { absolute: false, enabled: true, display: { left: ["counter"], middle: ["zoomIn", "zoomOut", "toggle1to1", "reset"], right: ["close"] } },
    },
    on: {
      destroy: () => {
        montados.splice(0).forEach((m) => unmount(m));
        aoFechar();
      },
    },
  } as never);

  // show() não devolve a instância nesta versão; a recém-aberta é a corrente.
  const inst = Fancybox.getInstance();
  return {
    secao,
    proximo: () => inst?.getCarousel()?.next(),
    anterior: () => inst?.getCarousel()?.prev(),
    fechar: () => inst?.close(),
    bloco: () => evidencias[inst?.getCarousel()?.getPageIndex() ?? -1]?.indice ?? -1,
  };
}
