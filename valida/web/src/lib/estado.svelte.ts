// Estado da sessão em runes. Toda ação que grava passa pela api; a tela só avança depois do servidor confirmar.
import type { Api, CorpoResposta, EstadoResposta, Grupo, Item, Resposta } from "./tipos";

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
    rascunhos,
    escolhas,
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
      try {
        const { em } = await api.gravar(id, corpo);
        respostas[id] = { estado: corpo.estado, texto: corpo.texto ?? "", opcao: corpo.opcao ?? null, em, rodada };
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
