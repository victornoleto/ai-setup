// Regras do contrato que a página precisa antes de perguntar ao servidor. Espelham sessao.py (Respostas._veredito).
import type { Anotacao, Bloco, Decisao, Secao, Veredito } from "./tipos";

/** Pedido aberto: comentário, pergunta ou risco cuja última mensagem não é do agente. Joinha nunca é pedido. */
export function aberto(a: Anotacao): boolean {
  return a.tipo !== "joinha" && a.conversa.at(-1)?.de !== "agente";
}

export function decisoesDe(blocos: Bloco[]): string[] {
  return blocos.flatMap((b) => (b.tipo === "decidir" ? [b.id] : []));
}

export function vereditoDe(secoes: Secao[], anotacoes: Anotacao[], decisoes: Record<string, Decisao>, abertura: Bloco[] = []): Veredito {
  if (anotacoes.some(aberto)) return "mudancas";
  const perguntas = [...decisoesDe(abertura), ...secoes.flatMap((s) => decisoesDe(s.blocos))];
  const completo = secoes.every((s) => s.estado === "aprovada") && perguntas.every((id) => id in decisoes);
  return completo ? "aprovada" : "pendente";
}

export type Selo = "aprovada" | "mudou" | "nova" | "espera";

/** O selo da seção: a aprovação vence; depois, o que mudou desde o último envio. */
export function estadoSelo(s: Secao): Selo {
  if (s.estado === "aprovada") return "aprovada";
  return s.mudou ? "mudou" : s.nova ? "nova" : "espera";
}
