// Tecla → ação. Função pura: o App decide o que cada ação faz no contexto (tabela "Teclado" da spec).

export type Acao =
  | "aprovar"
  | "proxima"
  | "anterior"
  | "evidencia"
  | "resumo"
  | "esc"
  | "ctrlEnter"
  | "slideProximo"
  | "slideAnterior"
  | "arquivoProximo"
  | "arquivoAnterior"
  | "comentar"
  | "perguntar"
  | "riscar"
  | "joinha"
  | "regiao";

// galeria: a evidência aberta no palco. modal: o arquivo aberto no palco. Os dois cobrem sumário e leitura.
// selecao: há um trecho, linhas ou região esperando virar anotação.
export type Contexto = { emCampo: boolean; galeria: boolean; modal: boolean; resumo: boolean; selecao?: boolean };
export type Tecla = { key: string; ctrlKey: boolean; altKey: boolean; metaKey: boolean; shiftKey: boolean };

const NA_SELECAO: Record<string, Acao> = { c: "comentar", q: "perguntar", d: "riscar", l: "joinha" };
// Só com a leitura à vista: aprovar ou trocar de seção sem ver o texto seria um engano.
const NA_LEITURA: Record<string, Acao> = { a: "aprovar", j: "proxima", k: "anterior", e: "evidencia", r: "resumo" };

export function acaoDaTecla(ev: Tecla, ctx: Contexto): Acao | null {
  if (ev.key === "Enter" && (ev.ctrlKey || ev.metaKey)) return "ctrlEnter";
  if (ev.key === "Escape") return "esc";
  if (ev.ctrlKey || ev.altKey || ev.metaKey) return null;
  if (ctx.emCampo || ctx.resumo) return null;

  const letra = ev.key.toLowerCase();
  if (ctx.selecao && letra in NA_SELECAO) return NA_SELECAO[letra];
  if (ctx.galeria) {
    if (ev.key === "ArrowRight") return "slideProximo";
    if (ev.key === "ArrowLeft") return "slideAnterior";
    return letra === "g" ? "regiao" : null;
  }
  if (ctx.modal) {
    if (ev.key === "ArrowRight") return "arquivoProximo";
    if (ev.key === "ArrowLeft") return "arquivoAnterior";
    return null;
  }
  return NA_LEITURA[letra] ?? null;
}
