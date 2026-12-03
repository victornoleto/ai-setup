// Estado da página em runes. Toda ação que grava passa pela api; a tela só muda depois do servidor confirmar.
import { ErroApi } from "./api";
import { aberto, vereditoDe } from "./regras";
import type { Anotacao, Api, ArquivoPatch, Bloco, Cabecalho, CorpoAnotacao, Decisao, Secao, Veredito } from "./tipos";

export type Tela = "carregando" | "documento" | "resumo" | "enviado" | "falhou";
export type Progresso = { total: number; aprovadas: number; faltando: number };

const INTERVALO_PULSO = 1500;
const novoId = () => `a${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;

/** `recarregar`: a rodada nova vem de outra subida do servidor, com outro token: só a página inteira o traz. */
export function criarEstado(api: Api, recarregar: () => void = () => location.reload()) {
  let titulo = $state("");
  let pasta = $state("");
  let rodada = $state(1);
  let cabecalho = $state<Cabecalho>({ repositorio: null, alvo: null, patch: null, veredito: null });
  let abertura = $state<Bloco[]>([]);
  let secoes = $state<Secao[]>([]);
  let arquivos = $state<ArquivoPatch[]>([]);
  let anotacoes = $state<Anotacao[]>([]);
  let decisoes = $state<Record<string, Decisao>>({});
  let comentarioGeral = $state("");
  let rascunhoGeral = $state<string | null>(null);
  let atualId = $state<string | null>(null);
  // Pedido de rolagem: muda de identidade a cada pedido (teclado, sumário, aprovar). A rolagem do leitor não pede.
  let rolagem = $state<{ id: string } | null>(null);
  let salvoEm = $state<string | null>(null);
  let naoSalvo = $state(new Set<string>());
  let erro = $state<string | null>(null);
  let tela = $state<Tela>("carregando");
  let enviando = $state(false);
  let salvando = $state(false);
  // Anotação que nunca chegou ao servidor: tentar de novo manda o alvo inteiro, não só o texto.
  const naoCriadas = new Map<string, CorpoAnotacao>();

  const progresso = $derived.by<Progresso>(() => {
    const aprovadas = secoes.filter((s) => s.estado === "aprovada").length;
    return { total: secoes.length, aprovadas, faltando: secoes.length - aprovadas };
  });
  const pedidosAbertos = $derived(anotacoes.filter(aberto));
  const veredito = $derived<Veredito>(vereditoDe(secoes, anotacoes, decisoes, abertura));

  const indice = (id: string | null) => secoes.findIndex((s) => s.id === id);

  function ir(id: string): void {
    if (indice(id) < 0) return;
    atualId = id;
    rolagem = { id };
    if (tela === "resumo") tela = "documento";
  }

  function falhou(e: unknown, prefixo = "Não salvou"): void {
    erro = e instanceof ErroApi && e.status === 403
      ? "Esta página é de uma rodada anterior. Recarregue."
      : `${prefixo}: ${mensagem(e)}`;
  }

  function marcar(id: string, salvo: boolean): void {
    const s = new Set(naoSalvo);
    if (salvo) s.delete(id);
    else s.add(id);
    naoSalvo = s;
  }

  /** Roda uma gravação; devolve o resultado, ou null se falhou (com o aviso já posto). */
  async function gravar<T>(fn: () => Promise<T>): Promise<T | null> {
    try {
      const r = await fn();
      erro = null;
      return r;
    } catch (e) {
      falhou(e);
      return null;
    }
  }

  async function aprovarUma(id: string): Promise<boolean> {
    const r = await gravar(() => api.aprovarSecao(id));
    const s = secoes[indice(id)];
    if (!r || !s) return false;
    s.estado = "aprovada";
    salvoEm = r.em;
    return true;
  }

  async function gravarAnotacao(id: string, corpo: Parameters<Api["gravarAnotacao"]>[1]): Promise<Anotacao | null> {
    const an = await gravar(() => api.gravarAnotacao(id, corpo));
    marcar(id, an !== null);
    if (!an) return null;
    naoCriadas.delete(id);
    const i = anotacoes.findIndex((a) => a.id === id);
    if (i < 0) anotacoes.push(an);
    else anotacoes[i] = an;
    salvoEm = an.conversa.at(-1)?.em || salvoEm;
    return an;
  }

  return {
    get titulo() { return titulo; },
    get pasta() { return pasta; },
    get rodada() { return rodada; },
    get cabecalho() { return cabecalho; },
    get abertura() { return abertura; },
    get secoes() { return secoes; },
    get arquivos() { return arquivos; },
    get anotacoes() { return anotacoes; },
    get decisoes() { return decisoes; },
    get atualId() { return atualId; },
    get atual(): Secao | undefined { return secoes[indice(atualId)]; },
    get rolagem() { return rolagem; },
    get salvoEm() { return salvoEm; },
    get naoSalvo() { return naoSalvo; },
    get erro() { return erro; },
    get tela() { return tela; },
    get enviando() { return enviando; },
    get progresso() { return progresso; },
    get pedidosAbertos() { return pedidosAbertos; },
    get veredito() { return veredito; },
    get comentarioGeral() { return comentarioGeral; },
    get rascunhoGeral() { return rascunhoGeral ?? comentarioGeral; },
    set rascunhoGeral(v: string) { rascunhoGeral = v; },
    indice,
    anotacoesDe: (secaoId: string): Anotacao[] => anotacoes.filter((a) => a.secao === secaoId),
    /** O número do cartão: a posição na lista, a partir de 1. */
    numero: (anId: string): number => anotacoes.findIndex((a) => a.id === anId) + 1,

    async carregar(): Promise<void> {
      try {
        const s = await api.carregarSessao();
        ({ titulo, pasta, rodada, cabecalho, abertura, secoes, arquivos, anotacoes, decisoes } = s);
        comentarioGeral = s.comentario_geral;
        const primeira = secoes.find((x) => x.estado !== "aprovada") ?? secoes[0];
        atualId = primeira?.id ?? null;
        if (primeira && primeira !== secoes[0]) rolagem = { id: primeira.id };
        tela = "documento";
      } catch (e) {
        erro = mensagem(e);
        tela = "falhou";
      }
    },

    ir,
    /** A seção em leitura mudou porque o leitor rolou: não pede rolagem. */
    marcarLeitura(id: string): void {
      if (indice(id) >= 0) atualId = id;
    },
    proxima(): void {
      const i = indice(atualId);
      if (i >= 0 && i < secoes.length - 1) ir(secoes[i + 1].id);
    },
    anterior(): void {
      const i = indice(atualId);
      if (i > 0) ir(secoes[i - 1].id);
    },

    /** Aprova e vai à próxima seção não aprovada (depois desta, ou a primeira que falta); sem nenhuma, o resumo. */
    async aprovar(id: string): Promise<void> {
      // Uma gravação por vez: a tecla repetida antes do servidor confirmar não aprova a seção seguinte.
      if (salvando) return;
      salvando = true;
      try {
        if (!(await aprovarUma(id))) return;
        const faltam = secoes.filter((s) => s.estado !== "aprovada");
        const i = indice(id);
        const alvo = faltam.find((s) => indice(s.id) > i) ?? faltam[0];
        if (alvo) ir(alvo.id);
        else tela = "resumo";
      } finally {
        salvando = false;
      }
    },

    async desaprovar(id: string): Promise<void> {
      const s = secoes[indice(id)];
      if (s && (await gravar(() => api.desaprovarSecao(id).then(() => true)))) s.estado = "pendente";
    },

    async aprovarFaltantes(): Promise<void> {
      for (const s of secoes.filter((x) => x.estado !== "aprovada")) if (!(await aprovarUma(s.id))) return;
    },

    /** Cria a anotação. Se não gravar, ela fica na lista marcada como não salva, para o texto não se perder. */
    async anotar(corpo: CorpoAnotacao): Promise<Anotacao | null> {
      const id = novoId();
      const an = await gravarAnotacao(id, corpo);
      if (an) return an;
      const { texto, ...alvo } = corpo;
      naoCriadas.set(id, corpo);
      anotacoes.push({ ...alvo, id, conversa: texto ? [{ de: "dono", texto, rodada, em: "" }] : [] });
      return null;
    },

    /** Texto do dono num cartão: edita a mensagem dele desta rodada ou responde ao agente (o servidor decide). */
    async responder(anId: string, texto: string): Promise<boolean> {
      const an = anotacoes.find((a) => a.id === anId);
      if (!an) return false;
      const criar = naoCriadas.get(anId);
      return (await gravarAnotacao(anId, criar ? { ...criar, texto } : { tipo: an.tipo, texto })) !== null;
    },

    async remover(anId: string): Promise<void> {
      // A que nunca chegou ao servidor sai só daqui.
      if (!naoCriadas.has(anId) && !(await gravar(() => api.removerAnotacao(anId).then(() => true)))) return;
      naoCriadas.delete(anId);
      marcar(anId, true);
      anotacoes = anotacoes.filter((a) => a.id !== anId);
    },

    async decidir(id: string, corpo: { opcao?: string; texto?: string }): Promise<void> {
      const r = await gravar(() => api.decidir(id, corpo));
      if (!r) return;
      decisoes[id] = { opcao: corpo.opcao ?? null, texto: corpo.texto ?? "", em: r.em, rodada };
      salvoEm = r.em;
    },

    async desfazerDecisao(id: string): Promise<void> {
      if (await gravar(() => api.desfazerDecisao(id).then(() => true))) delete decisoes[id];
    },

    async gravarGeral(texto: string): Promise<void> {
      if (!(await gravar(() => api.gravarGeral(texto).then(() => true)))) return;
      comentarioGeral = texto;
      if (rascunhoGeral === texto) rascunhoGeral = null;
      // o servidor não devolve a hora desta gravação: vale a do navegador, só para o indicador "Salvo"
      salvoEm = new Date().toISOString();
    },

    abrirResumo(): void { if (tela === "documento") tela = "resumo"; },
    voltar(): void { if (tela === "resumo") tela = "documento"; },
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
        falhou(e, "Não enviou");
      } finally {
        enviando = false;
      }
    },

    /** Depois do envio: consulta o servidor até a rodada seguinte abrir nesta pasta, e recarrega. Devolve o parar. */
    esperarVersao(): () => void {
      let parado = false;
      let timer: ReturnType<typeof setTimeout>;
      const consultar = async () => {
        try {
          const p = await api.pulso(pasta);
          if (!parado && p.pasta === pasta && p.rodada > rodada) {
            parado = true;
            return recarregar();
          }
        } catch {
          // entre as rodadas o servidor está fora do ar: segue consultando
        }
        if (!parado) timer = setTimeout(consultar, INTERVALO_PULSO);
      };
      timer = setTimeout(consultar, INTERVALO_PULSO);
      return () => {
        parado = true;
        clearTimeout(timer);
      };
    },
  };
}

export type Estado = ReturnType<typeof criarEstado>;

function mensagem(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
