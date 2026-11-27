// Tecla → ação. Função pura: o App decide o que cada ação faz no contexto (tabela "Teclado" da spec).

export type Acao =
  | "aprovar"
  | "focarCampo"
  | "pular"
  | "proximo"
  | "anterior"
  | { opcao: number }
  | "evidencia"
  | "resumo"
  | "esc"
  | "ctrlEnter"
  | "slideProximo"
  | "slideAnterior";

// galeria: Fancybox aberto ao lado do painel de resposta. O painel continua respondendo ao teclado.
export type Contexto = { emCampo: boolean; galeria: boolean; resumo: boolean };
export type Tecla = { key: string; ctrlKey: boolean; altKey: boolean; metaKey: boolean; shiftKey: boolean };

const LETRAS: Record<string, Acao> = {
  a: "aprovar",
  m: "focarCampo",
  p: "pular",
  j: "proximo",
  k: "anterior",
  e: "evidencia",
  r: "resumo",
};

export function acaoDaTecla(ev: Tecla, ctx: Contexto): Acao | null {
  if (ev.key === "Enter" && (ev.ctrlKey || ev.metaKey)) return "ctrlEnter";
  if (ev.key === "Escape") return "esc";
  if (ev.ctrlKey || ev.altKey || ev.metaKey) return null;
  if (ctx.emCampo || ctx.resumo) return null;

  let acao: Acao | null = null;
  if (ev.key === "ArrowRight") acao = ctx.galeria ? "slideProximo" : "proximo";
  else if (ev.key === "ArrowLeft") acao = ctx.galeria ? "slideAnterior" : "anterior";
  else if (/^[1-9]$/.test(ev.key)) acao = { opcao: Number(ev.key) };
  else acao = LETRAS[ev.key.toLowerCase()] ?? null;

  if (ctx.galeria && acao === "evidencia") return null;
  return acao;
}
