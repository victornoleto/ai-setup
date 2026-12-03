// Anotação no estilo do plannotator: selecione um trecho (texto, linhas do diff ou região de imagem) e anote ali.
// Um só anotador por página. Os alvos de texto se registram com `use:anotavel={"<secaoId>/<bloco>"}`. O destaque usa
// a CSS Custom Highlight API (::highlight), que pinta sem tocar no DOM que o Svelte controla.
import { tick, untrack } from "svelte";
import { ancoraDe, rangeDe } from "./ancora";
import type { Estado } from "./estado.svelte";
import type { Anotacao, Bloco, CorpoAnotacao, Linhas, Regiao, TipoAnotacao } from "./tipos";

export type Retangulo = { x: number; y: number; w: number; h: number };
export type Pendente = {
  secao: string;
  /** null: a seção inteira, ou o arquivo do modal */
  bloco: number | null;
  arquivo: string | null;
  trecho?: string;
  ancora?: { de: number; ate: number };
  linhas?: Linhas;
  regiao?: Regiao;
  /** seleção de linhas no diff: arquivo e intervalo de linhas (índices na lista do arquivo) */
  diff?: { arquivo: number; de: number; ate: number };
  rect: Retangulo;
};
export type TipoTexto = "comentario" | "pergunta";

export const ROTULOS_RAPIDOS: readonly { rotulo: string; tipo: TipoTexto }[] = [
  { rotulo: "Está errado", tipo: "comentario" },
  { rotulo: "Por quê?", tipo: "pergunta" },
  { rotulo: "Teste isto", tipo: "comentario" },
];
export const PALAVRA_TIPO: Record<TipoAnotacao, string> = {
  comentario: "Comentário",
  pergunta: "Pergunta",
  riscar: "Riscar",
  joinha: "Joinha",
};
export const AVISO_BLOCO = "Selecione dentro de um bloco só";
const MAX_TRECHO = 4000;

export const alvoDe = (secao: string, bloco: number) => `${secao}/${bloco}`;
const retangulo = (r: DOMRect): Retangulo => ({ x: r.left, y: r.top, w: r.width, h: r.height });
const temHighlight = () => typeof CSS !== "undefined" && "highlights" in CSS && typeof Highlight !== "undefined";

class Anotador {
  estado: Estado | null = null;
  abrirEvidencia: ((secao: string, bloco: number) => void) | null = null;
  abrirArquivo: ((caminho: string, linha: number | undefined, secao: string) => void) | null = null;
  pendente = $state<Pendente | null>(null);
  /** o popover está aberto, escrevendo um comentário ou uma pergunta */
  editando = $state<TipoTexto | null>(null);
  rascunho = $state("");
  ativa = $state<string | null>(null);
  /** a seleção saiu do bloco: nada a anotar, só o aviso */
  aviso = $state<Retangulo | null>(null);
  /** modo de desenhar região na imagem aberta na galeria */
  desenhando = $state(false);
  /** anotações de texto cujo trecho saiu do documento numa rodada nova: o cartão avisa */
  soltas = $state<ReadonlySet<string>>(new Set());
  private raizes = new Map<string, Set<HTMLElement>>();
  private ativaTimer: ReturnType<typeof setTimeout> | undefined;
  private origem: HTMLElement | null = null;

  ligar(estado: Estado, abrirEvidencia: Anotador["abrirEvidencia"], abrirArquivo: Anotador["abrirArquivo"] = null): void {
    this.estado = estado;
    this.abrirEvidencia = abrirEvidencia;
    this.abrirArquivo = abrirArquivo;
  }

  registrar(alvo: string, el: HTMLElement): () => void {
    let s = this.raizes.get(alvo);
    if (!s) this.raizes.set(alvo, (s = new Set()));
    s.add(el);
    el.dataset.alvo = alvo;
    queueMicrotask(() => this.repintar());
    return () => {
      s.delete(el);
      this.repintar();
    };
  }

  private raizDe(no: Node): HTMLElement | null {
    const el = (no instanceof Element ? no : no.parentElement)?.closest<HTMLElement>("[data-alvo]");
    return el && this.raizes.get(el.dataset.alvo!)?.has(el) ? el : null;
  }

  /** Lê a seleção da página; se cair inteira num alvo registrado, vira o pendente. Se sair do bloco, avisa. */
  lerSelecao(): void {
    if (this.editando) return;
    const sel = typeof getSelection === "function" ? getSelection() : null;
    if (!sel || sel.isCollapsed || !sel.rangeCount) {
      this.aviso = null;
      if (this.pendente?.ancora) this.pendente = null;
      return;
    }
    const range = sel.getRangeAt(0);
    const trecho = range.toString();
    if (!trecho.trim()) return;
    const raiz = this.raizDe(range.startContainer) ?? this.raizDe(range.endContainer);
    if (!raiz) {
      this.aviso = null;
      return;
    }
    // O clique triplo costuma terminar no começo do bloco seguinte: vale se o que sobra dentro do alvo é o mesmo texto.
    const dentro = range.cloneRange();
    if (!raiz.contains(range.startContainer)) dentro.setStart(raiz, 0);
    if (!raiz.contains(range.endContainer)) dentro.setEnd(raiz, raiz.childNodes.length);
    const rect = retangulo(range.getBoundingClientRect());
    if (dentro.toString().trim() !== trecho.trim()) {
      if (this.pendente?.ancora) this.pendente = null;
      this.aviso = rect;
      return;
    }
    const [secao, bloco] = separar(raiz.dataset.alvo!);
    this.aviso = null;
    this.pendente = { secao, bloco, arquivo: null, trecho: dentro.toString().slice(0, MAX_TRECHO), ancora: ancoraDe(raiz, dentro), rect: retangulo(dentro.getBoundingClientRect()) };
  }

  descartar(): void {
    this.pendente = null;
    this.editando = null;
    this.rascunho = "";
    this.desenhando = false;
    this.aviso = null;
    getSelection?.()?.removeAllRanges();
    this.origem?.focus();
    this.origem = null;
  }

  /** Riscar pede um trecho; joinha, um ponto (trecho, linhas ou região). A seção inteira só aceita texto. */
  pode(tipo: TipoAnotacao): boolean {
    const p = this.pendente;
    if (!p) return false;
    if (tipo === "riscar") return !!p.trecho;
    if (tipo === "joinha") return !!(p.trecho || p.linhas || p.regiao);
    return true;
  }

  comentar(tipo: TipoTexto = "comentario"): void {
    if (this.pendente) this.editando = tipo;
  }

  /** Abre o popover para a seção inteira. `origem`: o botão, para o popover nascer ao lado e o foco voltar a ele. */
  comentarSecao(secaoId: string, origem?: HTMLElement): void {
    this.descartar();
    const r = origem?.getBoundingClientRect();
    this.origem = origem ?? null;
    this.pendente = { secao: secaoId, bloco: null, arquivo: null, rect: r ? retangulo(r) : { x: innerWidth / 2, y: innerHeight / 3, w: 0, h: 0 } };
    this.editando = "comentario";
  }

  async criar(tipo: TipoAnotacao, texto?: string): Promise<boolean> {
    const p = this.pendente;
    const e = this.estado;
    if (!p || !e || !this.pode(tipo)) return false;
    const t = (texto ?? "").trim();
    if ((tipo === "comentario" || tipo === "pergunta") && !t) return false;
    const corpo: CorpoAnotacao = { tipo, secao: p.secao, bloco: p.bloco, arquivo: p.arquivo };
    if (p.trecho) corpo.trecho = p.trecho;
    if (p.ancora) corpo.ancora = p.ancora;
    if (p.linhas) corpo.linhas = p.linhas;
    if (p.regiao) corpo.regiao = p.regiao;
    if (t) corpo.texto = t;
    // A seleção sai na hora (dá para marcar o próximo trecho enquanto grava). Se a gravação falhar, o texto não se
    // perde: a anotação fica no painel como "não salva", com o botão de tentar de novo.
    this.descartar();
    return (await e.anotar(corpo)) !== null;
  }

  /** Onde o trecho da anotação está no documento: no bloco da âncora ou, se o texto mudou de lugar, na seção dela. */
  private rangesDa(an: Pick<Anotacao, "secao" | "bloco" | "ancora" | "trecho">): Range[] {
    if (!an.ancora || an.bloco === null) return [];
    const { de, ate } = an.ancora;
    const proprio = alvoDe(an.secao, an.bloco);
    const achar = (raizes: Iterable<HTMLElement>, d: number, a: number) =>
      [...raizes].flatMap((raiz) => rangeDe(raiz, d, a, an.trecho) ?? []);
    const aqui = achar(this.raizes.get(proprio) ?? [], de, ate);
    if (aqui.length || !an.trecho) return aqui;
    for (const [alvo, raizes] of this.raizes) {
      if (alvo === proprio || separar(alvo)[0] !== an.secao) continue;
      const la = achar(raizes, 0, 0);
      if (la.length) return la;
    }
    return [];
  }

  /** O trecho da anotação no documento, se ela aponta para um texto que está na tela. */
  rangeDa(an: Pick<Anotacao, "secao" | "bloco" | "ancora" | "trecho">): Range | null {
    return this.rangesDa(an)[0] ?? null;
  }

  /** Leva a tela até a anotação e a destaca por um instante. */
  async focar(id: string): Promise<void> {
    const e = this.estado;
    const an = e?.anotacoes.find((a) => a.id === id);
    if (!e || !an) return;
    this.ativa = id;
    clearTimeout(this.ativaTimer);
    this.ativaTimer = setTimeout(() => (this.ativa === id ? (this.ativa = null) : null), 1600);
    if (e.tela === "resumo") {
      e.voltar();
      await tick();
    }
    if (an.arquivo) return void this.abrirArquivo?.(an.arquivo, an.linhas?.de, an.secao);
    if (an.regiao && an.bloco !== null) return void this.abrirEvidencia?.(an.secao, an.bloco);
    const el = document.querySelector(`[data-anot-linha="${id}"]`) ?? this.rangeDa(an)?.startContainer.parentElement;
    if (el) el.scrollIntoView({ block: "center" });
    else e.ir(an.secao);
  }

  /** Pinta os trechos anotados, o pendente e o ativo. Lê estado reativo: chame num $effect. */
  repintar(): void {
    const ans = this.estado?.anotacoes ?? [];
    const pend = this.pendente;
    const ativa = this.ativa;
    const editando = this.editando;
    const grupos: Record<string, Range[]> = {
      "anot-comentario": [], "anot-pergunta": [], "anot-riscar": [], "anot-joinha": [], "anot-ativa": [], "anot-pendente": [],
    };
    const soltas = new Set<string>();
    for (const an of ans) {
      if (!an.ancora || an.bloco === null) continue;
      const ranges = this.rangesDa(an);
      grupos[`anot-${an.tipo}`].push(...ranges);
      if (an.id === ativa) grupos["anot-ativa"].push(...ranges);
      // Solta: o documento está na tela, o bloco dela já tem texto (log chega por fetch) e o trecho não está lá.
      const carregando = [...(this.raizes.get(alvoDe(an.secao, an.bloco)) ?? [])].some((r) => !r.textContent);
      if (!ranges.length && this.raizes.size && !carregando) soltas.add(an.id);
    }
    const antes = untrack(() => this.soltas);
    if (soltas.size !== antes.size || [...soltas].some((id) => !antes.has(id))) this.soltas = soltas;
    if (!temHighlight()) return;
    if (pend?.ancora && pend.bloco !== null && editando) {
      const r = this.rangeDa(pend);
      if (r) grupos["anot-pendente"].push(r);
    }
    for (const [nome, ranges] of Object.entries(grupos)) CSS.highlights.set(nome, new Highlight(...ranges));
  }
}

function separar(alvo: string): [string, number] {
  const i = alvo.lastIndexOf("/");
  return [alvo.slice(0, i), Number(alvo.slice(i + 1))];
}

export const anotador = new Anotador();

/** `use:anotavel={"<secaoId>/<bloco>"}`: o texto dentro do elemento pode ser selecionado e anotado. */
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

const nomeDe = (caminho: string) => caminho.split("/").pop() ?? caminho;
const faixa = ({ de, ate, lado }: Linhas) => `${de === ate ? de : `${de}–${ate}`}${lado === "antigo" ? " (antes)" : ""}`;

/** Onde a anotação aponta, em palavras: "Texto", "Seção inteira", "x.html:13–14", "Imagem · região". */
export function descreverAlvo(an: Pick<Anotacao, "bloco" | "arquivo" | "linhas" | "regiao">, blocos: Bloco[] = []): string {
  if (an.arquivo) return an.linhas ? `${nomeDe(an.arquivo)}:${faixa(an.linhas)}` : `${nomeDe(an.arquivo)} · arquivo inteiro`;
  if (an.bloco === null) return "Seção inteira";
  if (an.linhas) return `${nomeDe(an.linhas.arquivo)}:${faixa(an.linhas)}`;
  const b = blocos[an.bloco];
  if (an.regiao) return `${(b?.tipo === "imagem" && b.legenda) || "Imagem"} · região`;
  if (b?.tipo === "log") return b.legenda || "Log";
  if (b?.tipo === "diff") return b.legenda || "Diff";
  return "Texto";
}
