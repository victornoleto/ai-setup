// Anotação no estilo do plannotator: selecione um trecho (texto, linhas do diff ou região de imagem) e comente ali.
// Um só anotador por página. Os alvos de texto se registram com `use:anotavel`. O destaque usa a CSS Custom
// Highlight API (::highlight), que pinta sem tocar no DOM que o Svelte controla.
import { ancoraDe, rangeDe } from "./ancora";
import type { Estado } from "./estado.svelte";
import type { Anotacao, Item } from "./tipos";

export type Retangulo = { x: number; y: number; w: number; h: number };
export type Pendente = {
  alvo: string;
  trecho?: string;
  ancora?: { de: number; ate: number };
  linhas?: Anotacao["linhas"];
  regiao?: Anotacao["regiao"];
  /** seleção de linhas no diff: arquivo e intervalo de linhas (índices na lista do arquivo) */
  diff?: { arquivo: number; de: number; ate: number };
  rect: Retangulo;
};

export const ROTULOS_RAPIDOS = ["Está errado", "Por quê?", "Teste isto"] as const;
const MAX_TRECHO = 4000;

const retangulo = (r: DOMRect): Retangulo => ({ x: r.left, y: r.top, w: r.width, h: r.height });
const novoId = () => `a${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
const temHighlight = () => typeof CSS !== "undefined" && "highlights" in CSS && typeof Highlight !== "undefined";

class Anotador {
  estado: Estado | null = null;
  abrirEvidencia: ((i: number) => void) | null = null;
  pendente = $state<Pendente | null>(null);
  editando = $state(false);
  rascunho = $state("");
  ativa = $state<string | null>(null);
  /** modo de desenhar região na imagem aberta na galeria */
  desenhando = $state(false);
  private raizes = new Map<string, Set<HTMLElement>>();
  private ativaTimer: ReturnType<typeof setTimeout> | undefined;

  ligar(estado: Estado, abrirEvidencia: (i: number) => void): void {
    this.estado = estado;
    this.abrirEvidencia = abrirEvidencia;
  }

  registrar(alvo: string, el: HTMLElement): () => void {
    let s = this.raizes.get(alvo);
    if (!s) this.raizes.set(alvo, (s = new Set()));
    s.add(el);
    queueMicrotask(() => this.repintar());
    return () => {
      s.delete(el);
      this.repintar();
    };
  }

  /** Lê a seleção da página; se cair inteira num alvo registrado, vira o pendente. */
  lerSelecao(): void {
    if (this.editando) return;
    const sel = typeof getSelection === "function" ? getSelection() : null;
    if (!sel || sel.isCollapsed || !sel.rangeCount) {
      if (this.pendente?.ancora) this.pendente = null;
      return;
    }
    const range = sel.getRangeAt(0);
    const trecho = range.toString();
    if (!trecho.trim()) return;
    for (const [alvo, els] of this.raizes) {
      for (const el of els) {
        if (el.contains(range.startContainer) && el.contains(range.endContainer)) {
          this.pendente = { alvo, trecho: trecho.slice(0, MAX_TRECHO), ancora: ancoraDe(el, range), rect: retangulo(range.getBoundingClientRect()) };
          return;
        }
      }
    }
  }

  descartar(): void {
    this.pendente = null;
    this.editando = false;
    this.rascunho = "";
    this.desenhando = false;
    getSelection?.()?.removeAllRanges();
  }

  comentar(): void {
    if (this.pendente) this.editando = true;
  }

  async criar(tipo: Anotacao["tipo"], texto?: string): Promise<boolean> {
    const p = this.pendente;
    const e = this.estado;
    const id = e?.atualId;
    if (!p || !e || !id) return false;
    const t = (texto ?? "").trim();
    if (tipo === "comentario" && !t) return false;
    const an: Anotacao = { id: novoId(), alvo: p.alvo, tipo };
    if (p.trecho) an.trecho = p.trecho;
    if (p.ancora) an.ancora = p.ancora;
    if (p.linhas) an.linhas = p.linhas;
    if (p.regiao) an.regiao = p.regiao;
    if (t) an.texto = t;
    // Riscar e rótulo rápido liberam a seleção na hora (dá para selecionar o próximo trecho enquanto grava);
    // o popover só fecha depois de salvar, para não perder o texto se a gravação falhar.
    if (!this.editando) this.descartar();
    const ok = await e.anotar(id, an);
    if (ok && this.pendente === p) this.descartar();
    return ok;
  }

  /** Leva a tela até a anotação e a destaca por um instante. */
  focar(id: string): void {
    const e = this.estado;
    const an = e?.atualId ? e.anotacoesDe(e.atualId).find((a) => a.id === id) : undefined;
    if (!an) return;
    this.ativa = id;
    clearTimeout(this.ativaTimer);
    this.ativaTimer = setTimeout(() => (this.ativa === id ? (this.ativa = null) : null), 1600);
    if (an.regiao) {
      const i = Number(an.alvo.split(":")[1]);
      if (!Number.isNaN(i)) this.abrirEvidencia?.(i);
      return;
    }
    let el: Element | null = document.querySelector(`[data-anot-linha="${id}"]`);
    if (!el && an.ancora) {
      for (const raiz of this.raizes.get(an.alvo) ?? []) {
        const r = rangeDe(raiz, an.ancora.de, an.ancora.ate, an.trecho);
        if (r) {
          el = r.startContainer.parentElement;
          break;
        }
      }
    }
    el?.scrollIntoView({ block: "center", behavior: "smooth" });
  }

  /** Pinta os trechos anotados do item atual, o pendente e o ativo. Lê estado reativo: chame num $effect. */
  repintar(): void {
    const e = this.estado;
    const ans = e?.atualId ? e.anotacoesDe(e.atualId) : [];
    const pend = this.pendente;
    const ativa = this.ativa;
    if (!temHighlight()) return;
    const grupos: Record<string, Range[]> = { "anot-comentario": [], "anot-riscar": [], "anot-ativa": [], "anot-pendente": [] };
    for (const an of ans) {
      if (!an.ancora) continue;
      for (const raiz of this.raizes.get(an.alvo) ?? []) {
        const r = rangeDe(raiz, an.ancora.de, an.ancora.ate, an.trecho);
        if (!r) continue;
        grupos[an.tipo === "riscar" ? "anot-riscar" : "anot-comentario"].push(r);
        if (an.id === ativa) grupos["anot-ativa"].push(r);
      }
    }
    if (pend?.ancora && this.editando) {
      for (const raiz of this.raizes.get(pend.alvo) ?? []) {
        const r = rangeDe(raiz, pend.ancora.de, pend.ancora.ate, pend.trecho);
        if (r) grupos["anot-pendente"].push(r);
      }
    }
    for (const [nome, ranges] of Object.entries(grupos)) CSS.highlights.set(nome, new Highlight(...ranges));
  }
}

export const anotador = new Anotador();

/** `use:anotavel={"contexto"}`: o texto dentro do elemento pode ser selecionado e anotado. */
export function anotavel(node: HTMLElement, alvo: string) {
  let sair = anotador.registrar(alvo, node);
  // Conteúdo que chega depois (log carregado por fetch) muda os deslocamentos: repinta.
  const obs = typeof MutationObserver !== "undefined" ? new MutationObserver(() => anotador.repintar()) : null;
  obs?.observe(node, { childList: true, subtree: true, characterData: true });
  return {
    update(novo: string) {
      sair();
      sair = anotador.registrar(novo, node);
    },
    destroy: () => {
      obs?.disconnect();
      sair();
    },
  };
}

/** Onde a anotação está, em palavras: "Contexto", "stats.diff · x.html:13–14", "Imagem 2 · região". */
export function descreverAlvo(item: Item, an: Pick<Anotacao, "alvo" | "linhas" | "regiao">): string {
  if (an.alvo === "contexto") return "Contexto";
  if (an.alvo === "agente") return "O agente conferiu";
  const i = Number(an.alvo.split(":")[1]);
  const ev = item.evidencias?.[i];
  const nome = ev?.legenda || `Evidência ${i + 1}`;
  if (an.linhas) {
    const { arquivo, de, ate, lado } = an.linhas;
    const faixa = de === ate ? `${de}` : `${de}–${ate}`;
    return `${nome} · ${arquivo}:${faixa}${lado === "antigo" ? " (antes)" : ""}`;
  }
  if (an.regiao) return `${nome} · região`;
  return nome;
}
