// Galeria de evidências no Fancybox, montada dentro de um "palco" que cobre lista + centro: o painel
// "Sua resposta" fica visível e editável enquanto a evidência está ampliada. O teclado é do App
// (keyboard: false aqui), para Esc dentro do campo de texto não fechar a galeria.
import { Fancybox } from "@fancyapps/ui/dist/fancybox/fancybox.js";
import { pt_BR } from "@fancyapps/ui/dist/fancybox/l10n/pt_BR.js";
import { mount, unmount } from "svelte";
import SlideEvidencia from "../components/SlideEvidencia.svelte";
import type { Evidencia } from "./tipos";

export type Galeria = { proximo(): void; anterior(): void; fechar(): void; indice(): number };

const legendaDe = (ev: Evidencia, i: number) => ev.legenda || `Evidência ${i + 1}`;

export function abrirGaleria(evidencias: Evidencia[], indice: number, palco: HTMLElement, aoFechar: () => void): Galeria {
  const montados: ReturnType<typeof mount>[] = [];
  const slides = evidencias.map((ev, i) => {
    const caption = legendaDe(ev, i);
    if (ev.tipo === "imagem") return { src: `/${ev.arquivo}`, type: "image", caption, alt: caption };
    if (ev.tipo === "video") return { src: `/${ev.arquivo}`, type: "html5video", caption };
    const div = document.createElement("div");
    div.className = "slide-html";
    montados.push(mount(SlideEvidencia, { target: div, props: { ev, legenda: caption, indice: i } }));
    return { html: div, caption };
  });

  Fancybox.show(slides, {
    parentEl: palco,
    startIndex: indice,
    keyboard: false as never,
    modal: false, // dialog não modal: o resto da página (painel de resposta) segue interativo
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
    proximo: () => inst?.getCarousel()?.next(),
    anterior: () => inst?.getCarousel()?.prev(),
    fechar: () => inst?.close(),
    indice: () => inst?.getCarousel()?.getPageIndex() ?? -1,
  };
}
