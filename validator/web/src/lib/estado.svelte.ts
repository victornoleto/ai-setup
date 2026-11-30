// Estado da sessão em runes. Toda ação que grava passa pela api; a tela só avança depois do servidor confirmar.
import type { Anotacao, Api, CorpoResposta, EstadoResposta, Grupo, Item, Resposta } from "./tipos";

export type Tela = "carregando" | "itens" | "resumo" | "enviado" | "falhou";
export type Progresso = {
  total: number;
  respondidos: number;
  faltando: number;
  porEstado: Record<EstadoResposta, number>;
};

export function criarEstado(api: Api) {
  let titulo = $state("");
  let pasta = $state("");
  let rodada = $state(1);
  let grupos = $state<Grupo[]>([]);
  let itens = $state<Item[]>([]);
  let respostas = $state<Record<string, Resposta>>({});
  let atualId = $state<string | null>(null);
  let salvoEm = $state<string | null>(null);
  let naoSalvo = $state(new Set<string>());
  let erro = $state<string | null>(null);
  let tela = $state<Tela>("carregando");
  let enviando = $state(false);
  let salvando = $state(false);
  const rascunhos = $state<Record<string, string>>({});
  const escolhas = $state<Record<string, string>>({});
  // Anotações por item: a fonte é esta lista; cada mudança grava na hora (sem navegar).
  const anotacoes = $state<Record<string, Anotacao[]>>({});
  let comentarioGeral = $state("");
  let rascunhoGeral = $state<string | null>(null);

  const progresso = $derived.by<Progresso>(() => {
    const porEstado: Record<EstadoResposta, number> = { aprovado: 0, mudanca: 0, pulado: 0, decidido: 0 };
    for (const it of itens) {
      const r = respostas[it.id];
      if (r) porEstado[r.estado]++;
    }
    const respondidos = porEstado.aprovado + porEstado.mudanca + porEstado.decidido;
    return { total: itens.length, respondidos, faltando: itens.length - respondidos - porEstado.pulado, porEstado };
  });

  function puladoAntes(id: string): boolean {
    const r = respostas[id];
    return r?.estado === "pulado" && (r.rodada ?? 0) < rodada;
  }

  function estadoDe(id: string): EstadoResposta | "espera" {
    const r = respostas[id];
    return !r || puladoAntes(id) ? "espera" : r.estado;
  }

  function pendentes(): string[] {
    return itens.filter((it) => !respostas[it.id] || puladoAntes(it.id)).map((it) => it.id);
  }

  function indice(id: string | null): number {
    return itens.findIndex((it) => it.id === id);
  }

  function irAoProximoPendente(): void {
    const p = pendentes();
    if (!p.length) {
      tela = "resumo";
      return;
    }
    const i = indice(atualId);
    atualId = p.find((id) => indice(id) > i) ?? p[0];
    tela = "itens";
  }

  return {
    get titulo() { return titulo; },
    get pasta() { return pasta; },
    get rodada() { return rodada; },
    get grupos() { return grupos; },
    get itens() { return itens; },
    get respostas() { return respostas; },
    get atualId() { return atualId; },
    get atual(): Item | undefined { return itens.find((it) => it.id === atualId); },
    get salvoEm() { return salvoEm; },
    get naoSalvo() { return naoSalvo; },
    get erro() { return erro; },
    get tela() { return tela; },
    get enviando() { return enviando; },
    get salvando() { return salvando; },
    get progresso() { return progresso; },
    get comentarioGeral() { return comentarioGeral; },
    get rascunhoGeral() { return rascunhoGeral ?? comentarioGeral; },
    set rascunhoGeral(v: string) { rascunhoGeral = v; },
    rascunhos,
    escolhas,
    anotacoesDe: (id: string): Anotacao[] => anotacoes[id] ?? [],
    pendentes,
    puladoAntes,
    estadoDe,
    indice,

    async carregar(): Promise<void> {
      try {
        const s = await api.carregarSessao();
        titulo = s.titulo;
        pasta = s.pasta;
        rodada = s.rodada;
        grupos = s.grupos;
        itens = s.itens;
        respostas = s.respostas;
        comentarioGeral = s.comentario_geral ?? "";
        for (const [id, r] of Object.entries(s.respostas)) if (r.anotacoes?.length) anotacoes[id] = [...r.anotacoes];
        const p = pendentes();
        if (p.length) {
          atualId = p[0];
          tela = "itens";
        } else {
          atualId = itens[0]?.id ?? null;
          tela = "resumo";
        }
      } catch (e) {
        erro = mensagem(e);
        tela = "falhou";
      }
    },

    async responder(id: string, corpo: CorpoResposta): Promise<boolean> {
      // Uma gravação por vez: a tecla repetida antes do servidor confirmar não responde o mesmo item de novo.
      if (salvando) return false;
      salvando = true;
      const ans = anotacoes[id] ?? [];
      if (ans.length) corpo = { ...corpo, anotacoes: $state.snapshot(ans) };
      try {
        const { em } = await api.gravar(id, corpo);
        respostas[id] = { estado: corpo.estado, texto: corpo.texto ?? "", opcao: corpo.opcao ?? null, em, rodada, anotacoes: corpo.anotacoes };
        naoSalvo.delete(id);
        naoSalvo = new Set(naoSalvo);
        salvoEm = em;
        erro = null;
        delete rascunhos[id];
        delete escolhas[id];
        atualId = id;
        irAoProximoPendente();
        return true;
      } catch (e) {
        naoSalvo = new Set(naoSalvo).add(id);
        erro = `Não salvou: ${mensagem(e)}`;
        return false;
      } finally {
        salvando = false;
      }
    },

    // Grava a lista de anotações do item sem navegar. Sem resposta (ou pulado), o item vira "mudança";
    // uma mudança que fica sem texto e sem anotação deixa de existir.
    async salvarAnotacoes(id: string): Promise<boolean> {
      const ans = $state.snapshot(anotacoes[id] ?? []);
      const r = respostas[id];
      const base = r && r.estado !== "pulado"
        ? { estado: r.estado, texto: r.texto ?? "", opcao: r.opcao ?? null }
        : { estado: "mudanca" as const, texto: (rascunhos[id] ?? "").trim(), opcao: null };
      try {
        if (base.estado === "mudanca" && !base.texto.trim() && !ans.length) {
          if (r) await api.apagar(id);
          delete respostas[id];
          erro = null;
          return true;
        }
        const corpo: CorpoResposta = { ...base, anotacoes: ans };
        const { em } = await api.gravar(id, corpo);
        respostas[id] = { ...base, em, rodada, anotacoes: ans.length ? ans : undefined };
        salvoEm = em;
        erro = null;
        return true;
      } catch (e) {
        naoSalvo = new Set(naoSalvo).add(id);
        erro = `Não salvou: ${mensagem(e)}`;
        return false;
      }
    },

    async anotar(id: string, an: Anotacao): Promise<boolean> {
      anotacoes[id] = [...(anotacoes[id] ?? []), an];
      return this.salvarAnotacoes(id);
    },

    async editarAnotacao(id: string, anId: string, texto: string): Promise<boolean> {
      anotacoes[id] = (anotacoes[id] ?? []).map((a) => (a.id === anId ? { ...a, texto } : a));
      return this.salvarAnotacoes(id);
    },

    async removerAnotacao(id: string, anId: string): Promise<boolean> {
      anotacoes[id] = (anotacoes[id] ?? []).filter((a) => a.id !== anId);
      return this.salvarAnotacoes(id);
    },

    async gravarGeral(texto: string): Promise<void> {
      try {
        await api.gravarGeral(texto);
        comentarioGeral = texto;
        if (rascunhoGeral === texto) rascunhoGeral = null;
        erro = null;
      } catch (e) {
        erro = `Não salvou: ${mensagem(e)}`;
      }
    },

    async desfazer(id: string): Promise<void> {
      try {
        await api.apagar(id);
        delete respostas[id];
        erro = null;
      } catch (e) {
        erro = `Não salvou: ${mensagem(e)}`;
      }
    },

    ir(id: string): void {
      if (indice(id) >= 0) {
        atualId = id;
        tela = "itens";
      }
    },
    proximo(): void {
      const i = indice(atualId);
      if (i >= 0 && i < itens.length - 1) atualId = itens[i + 1].id;
    },
    anterior(): void {
      const i = indice(atualId);
      if (i > 0) atualId = itens[i - 1].id;
    },
    proximoPendente: irAoProximoPendente,
    abrirResumo(): void { tela = "resumo"; },
    voltarAosItens(): void { if (tela === "resumo") tela = "itens"; },
    limparErro(): void { erro = null; },

    async enviar(): Promise<void> {
      if (enviando) return;
      enviando = true;
      try {
        if (rascunhoGeral !== null && rascunhoGeral !== comentarioGeral) {
          await api.gravarGeral(rascunhoGeral);
          comentarioGeral = rascunhoGeral;
          rascunhoGeral = null;
        }
        await api.enviar();
        tela = "enviado";
        erro = null;
      } catch (e) {
        erro = `Não enviou: ${mensagem(e)}`;
      } finally {
        enviando = false;
      }
    },
  };
}

export type Estado = ReturnType<typeof criarEstado>;

function mensagem(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
