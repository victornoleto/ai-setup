// O que cada resposta faz, usado pelos botões (painel lateral e faixa) e pelo teclado.
import type { Estado } from "./estado.svelte";
import type { ItemDecidir } from "./tipos";

export function textoDe(e: Estado, id: string): string {
  return e.rascunhos[id] ?? e.respostas[id]?.texto ?? "";
}

export function escolhaDe(e: Estado, id: string): string | null {
  return e.escolhas[id] ?? e.respostas[id]?.opcao ?? null;
}

export function recomendada(item: ItemDecidir) {
  return item.opcoes.find((o) => o.recomendada) ?? null;
}

export function criarAcoes(e: Estado) {
  return {
    aprovar() {
      const it = e.atual;
      if (it?.tipo === "validar") e.responder(it.id, { estado: "aprovado" });
    },
    podePedirMudanca(): boolean {
      const it = e.atual;
      return !!it && (textoDe(e, it.id).trim().length > 0 || e.anotacoesDe(it.id).length > 0);
    },
    pedirMudanca() {
      const it = e.atual;
      if (it?.tipo !== "validar") return;
      const texto = textoDe(e, it.id).trim();
      if (texto || e.anotacoesDe(it.id).length) e.responder(it.id, { estado: "mudanca", texto });
    },
    pular() {
      const it = e.atual;
      if (it) e.responder(it.id, { estado: "pulado", texto: textoDe(e, it.id).trim() || undefined });
    },
    escolher(n: number) {
      const it = e.atual;
      if (it?.tipo === "decidir" && n >= 1 && n <= it.opcoes.length) e.escolhas[it.id] = it.opcoes[n - 1].id;
    },
    rotuloDecidir(): "Confirmar" | "Aceitar a recomendada" {
      const it = e.atual;
      if (it?.tipo !== "decidir") return "Confirmar";
      return escolhaDe(e, it.id) || textoDe(e, it.id).trim() || !recomendada(it) ? "Confirmar" : "Aceitar a recomendada";
    },
    podeDecidir(): boolean {
      const it = e.atual;
      return it?.tipo === "decidir" && !!(escolhaDe(e, it.id) || textoDe(e, it.id).trim() || recomendada(it));
    },
    decidir() {
      const it = e.atual;
      if (it?.tipo !== "decidir") return;
      const texto = textoDe(e, it.id).trim();
      const opcao = escolhaDe(e, it.id) ?? (texto ? null : (recomendada(it)?.id ?? null));
      if (!opcao && !texto) return;
      e.responder(it.id, { estado: "decidido", opcao, texto: texto || undefined });
    },
  };
}

export type Acoes = ReturnType<typeof criarAcoes>;
