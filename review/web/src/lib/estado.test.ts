import { afterEach, describe, expect, it, vi } from "vitest";
import { ErroApi } from "./api";
import { criarEstado } from "./estado.svelte";
import type { Anotacao, Api, Bloco, CorpoAnotacao, Mensagem, Secao, SessaoApi } from "./tipos";

const EM = "2026-12-03T21:04:00-03:00";
const decidir: Bloco = { tipo: "decidir", id: "d1", pergunta: "P?", contexto: "", opcoes: [{ id: "x", rotulo: "X" }, { id: "y", rotulo: "Y" }] };
const sec = (id: string, extra: Partial<Secao> = {}): Secao => ({
  id, titulo: id, hash: `h-${id}`, estado: "pendente", mudou: false, nova: false, subtitulos: [], blocos: [{ tipo: "md", texto: "t" }], ...extra,
});
const aprovada = (id: string) => sec(id, { estado: "aprovada" });
const dono: Mensagem = { de: "dono", texto: "Por quê?", rodada: 1, em: EM };
const agente: Mensagem = { de: "agente", texto: "Porque sim.", rodada: 2, em: EM, estado: "respondido" };
const an = (id: string, extra: Partial<Anotacao> = {}): Anotacao => ({ id, tipo: "comentario", secao: "a", bloco: 0, arquivo: null, conversa: [dono], ...extra });
const corpo: CorpoAnotacao = { tipo: "comentario", secao: "a", bloco: 0, arquivo: null, trecho: "Vol", ancora: { de: 1, ate: 4 }, texto: "Por quê?" };

function sessao(extra: Partial<SessaoApi> = {}): SessaoApi {
  return {
    titulo: "T", pasta: "/tmp/s", rodada: 1, cabecalho: { repositorio: null, alvo: null, patch: null, veredito: null },
    abertura: [], secoes: [sec("a"), sec("b"), sec("c")], arquivos: [], anotacoes: [], decisoes: {}, comentario_geral: "", ...extra,
  };
}

function api(s: SessaoApi, falha?: Error): Api {
  const ou = <T>(v: T): T => {
    if (falha) throw falha;
    return v;
  };
  return {
    carregarSessao: vi.fn(async () => s),
    aprovarSecao: vi.fn(async () => ou({ em: EM })),
    desaprovarSecao: vi.fn(async () => ou(undefined)),
    gravarAnotacao: vi.fn(async (id: string, c: CorpoAnotacao) => {
      const { texto, ...alvo } = c;
      return ou({ ...alvo, id, conversa: texto ? [{ de: "dono", texto, rodada: s.rodada, em: EM }] : [] } as Anotacao);
    }),
    removerAnotacao: vi.fn(async () => ou(undefined)),
    decidir: vi.fn(async () => ou({ em: EM })),
    desfazerDecisao: vi.fn(async () => ou(undefined)),
    gravarGeral: vi.fn(async () => ou(undefined)),
    enviar: vi.fn(async () => ou({ veredito: "pendente" as const })),
    arquivo: vi.fn(async (caminho: string) => ({ caminho, hunks: [] })),
    pulso: vi.fn(async () => ({ rodada: s.rodada, pasta: s.pasta })),
  };
}

async function aberto(s: SessaoApi, falha?: Error) {
  const a = api(s, falha);
  const e = criarEstado(a);
  await e.carregar();
  return { a, e };
}

afterEach(() => vi.useRealTimers());

describe("abertura", () => {
  it("abre no documento, na primeira seção não aprovada", async () => {
    const { e } = await aberto(sessao({ secoes: [aprovada("a"), sec("b"), sec("c")] }));
    expect([e.tela, e.atualId]).toEqual(["documento", "b"]);
  });

  it("com tudo aprovado abre na primeira seção", async () => {
    const { e } = await aberto(sessao({ secoes: [aprovada("a"), aprovada("b")] }));
    expect([e.tela, e.atualId]).toEqual(["documento", "a"]);
  });

  it("falha ao carregar vira a tela de falha", async () => {
    const a = api(sessao());
    a.carregarSessao = vi.fn(async () => {
      throw new Error("rede");
    });
    const e = criarEstado(a);
    await e.carregar();
    expect([e.tela, e.erro]).toEqual(["falhou", "rede"]);
  });

  it("progresso conta as seções", async () => {
    const { e } = await aberto(sessao({ secoes: [aprovada("a"), sec("b"), sec("c")] }));
    expect(e.progresso).toEqual({ total: 3, aprovadas: 1, faltando: 2 });
  });
});

describe("seções", () => {
  it("aprovar grava, marca e vai à próxima não aprovada", async () => {
    const { a, e } = await aberto(sessao({ secoes: [sec("a"), aprovada("b"), sec("c")] }));
    await e.aprovar("a");
    expect(a.aprovarSecao).toHaveBeenCalledWith("a");
    expect(e.secoes[0].estado).toBe("aprovada");
    expect([e.atualId, e.rolagem?.id, e.salvoEm, e.tela]).toEqual(["c", "c", EM, "documento"]);
  });

  it("depois da última, volta à primeira que falta", async () => {
    const { e } = await aberto(sessao());
    e.ir("c");
    await e.aprovar("c");
    expect(e.atualId).toBe("a");
  });

  it("sem nenhuma faltando, aprovar abre o resumo", async () => {
    const { e } = await aberto(sessao({ secoes: [aprovada("a"), sec("b")] }));
    await e.aprovar("b");
    expect(e.tela).toBe("resumo");
  });

  it("desaprovar volta a seção a pendente e não muda de lugar", async () => {
    const { a, e } = await aberto(sessao({ secoes: [aprovada("a"), sec("b")] }));
    await e.desaprovar("a");
    expect(a.desaprovarSecao).toHaveBeenCalledWith("a");
    expect([e.secoes[0].estado, e.atualId]).toEqual(["pendente", "b"]);
  });

  it("aprovarFaltantes chama a API só para as pendentes e fica no resumo", async () => {
    const { a, e } = await aberto(sessao({ secoes: [aprovada("a"), sec("b"), sec("c")] }));
    e.abrirResumo();
    await e.aprovarFaltantes();
    expect(vi.mocked(a.aprovarSecao).mock.calls).toEqual([["b"], ["c"]]);
    expect([e.progresso.faltando, e.tela]).toEqual([0, "resumo"]);
  });

  it("proxima, anterior e ir pedem rolagem; marcarLeitura não", async () => {
    const { e } = await aberto(sessao());
    e.proxima();
    expect([e.atualId, e.rolagem?.id]).toEqual(["b", "b"]);
    e.anterior();
    e.anterior();
    expect([e.atualId, e.rolagem?.id]).toEqual(["a", "a"]);
    const pedido = e.rolagem;
    e.marcarLeitura("c");
    expect(e.atualId).toBe("c");
    expect(e.rolagem).toBe(pedido);
    e.proxima();
    expect(e.atualId).toBe("c");
    e.ir("nao-existe");
    expect(e.atualId).toBe("c");
  });

  it("uma gravação por vez: a tecla repetida não aprova duas vezes", async () => {
    const { a, e } = await aberto(sessao());
    await Promise.all([e.aprovar("a"), e.aprovar("a")]);
    expect(a.aprovarSecao).toHaveBeenCalledTimes(1);
  });
});

describe("anotações", () => {
  it("anotar grava e não muda de seção", async () => {
    const { a, e } = await aberto(sessao());
    e.ir("b");
    const feita = await e.anotar(corpo);
    expect(a.gravarAnotacao).toHaveBeenCalledWith(feita!.id, corpo);
    expect(feita!.id).toMatch(/^[a-z0-9]{1,64}$/);
    expect(e.anotacoes).toEqual([feita]);
    expect([e.atualId, e.tela, e.salvoEm]).toEqual(["b", "documento", EM]);
  });

  it("anotacoesDe separa por seção e numera na ordem da lista", async () => {
    const { e } = await aberto(sessao({ anotacoes: [an("a1"), an("a2", { secao: "b" }), an("a3")] }));
    expect(e.anotacoesDe("a").map((x) => x.id)).toEqual(["a1", "a3"]);
    expect(e.anotacoesDe("c")).toEqual([]);
    expect([e.numero("a1"), e.numero("a2"), e.numero("a3")]).toEqual([1, 2, 3]);
  });

  it("responder manda só o tipo e o texto, e troca a anotação pela que o servidor devolve", async () => {
    const s = sessao({ rodada: 2, anotacoes: [an("a1", { conversa: [dono, agente] })] });
    const a = api(s);
    const depois = an("a1", { conversa: [dono, agente, { de: "dono", texto: "Troque.", rodada: 2, em: EM }] });
    a.gravarAnotacao = vi.fn(async () => depois);
    const e = criarEstado(a);
    await e.carregar();
    await e.responder("a1", "Troque.");
    expect(a.gravarAnotacao).toHaveBeenCalledWith("a1", { tipo: "comentario", texto: "Troque." });
    expect(e.anotacoes[0].conversa).toHaveLength(3);
  });

  it("remover tira da lista", async () => {
    const { a, e } = await aberto(sessao({ anotacoes: [an("a1"), an("a2")] }));
    await e.remover("a1");
    expect(a.removerAnotacao).toHaveBeenCalledWith("a1");
    expect(e.anotacoes.map((x) => x.id)).toEqual(["a2"]);
  });

  it("pedidos abertos e veredito seguem as regras", async () => {
    const { e } = await aberto(sessao({
      secoes: [aprovada("a"), sec("b", { estado: "aprovada", blocos: [decidir] })],
      decisoes: { d1: { opcao: "x", texto: "", em: EM, rodada: 1 } },
      anotacoes: [an("a1", { tipo: "joinha", conversa: [] }), an("a2", { conversa: [dono, agente] })],
    }));
    expect([e.pedidosAbertos.length, e.veredito]).toEqual([0, "aprovada"]);
    await e.anotar(corpo);
    expect([e.pedidosAbertos.length, e.veredito]).toEqual([1, "mudancas"]);
  });
});

describe("decisões e comentário geral", () => {
  it("decidir e desfazer", async () => {
    const { a, e } = await aberto(sessao({ secoes: [sec("a", { blocos: [decidir] })] }));
    await e.decidir("d1", { opcao: "y" });
    expect(a.decidir).toHaveBeenCalledWith("d1", { opcao: "y" });
    expect(e.decisoes.d1).toEqual({ opcao: "y", texto: "", em: EM, rodada: 1 });
    await e.desfazerDecisao("d1");
    expect(e.decisoes.d1).toBeUndefined();
  });

  it("gravarGeral guarda o texto", async () => {
    const { a, e } = await aberto(sessao());
    e.rascunhoGeral = "No geral, bom.";
    await e.gravarGeral(e.rascunhoGeral);
    expect(a.gravarGeral).toHaveBeenCalledWith("No geral, bom.");
    expect(e.comentarioGeral).toBe("No geral, bom.");
  });

  it("gravarGeral marca o salvo, como as outras gravações", async () => {
    const { e } = await aberto(sessao());
    expect(e.salvoEm).toBeNull();
    await e.gravarGeral("ok");
    expect(e.salvoEm).toMatch(/^\d{4}-\d{2}-\d{2}T/);
  });
});

describe("falha ao gravar", () => {
  it("mantém a tela e a seção, e mostra Não salvou", async () => {
    const { e } = await aberto(sessao(), new Error("rede"));
    await e.aprovar("a");
    expect([e.secoes[0].estado, e.atualId, e.tela, e.erro]).toEqual(["pendente", "a", "documento", "Não salvou: rede"]);
    await e.decidir("d1", { opcao: "x" });
    expect(e.decisoes).toEqual({});
  });

  it("a anotação que não gravou fica na lista, marcada, e tentar de novo grava", async () => {
    const s = sessao();
    const a = api(s, new Error("rede"));
    const e = criarEstado(a);
    await e.carregar();
    const feita = await e.anotar(corpo);
    expect(feita).toBeNull();
    expect(e.anotacoes).toHaveLength(1);
    const id = e.anotacoes[0].id;
    expect([e.naoSalvo.has(id), e.anotacoes[0].conversa[0].texto, e.erro]).toEqual([true, "Por quê?", "Não salvou: rede"]);
    const bom = api(s);
    a.gravarAnotacao = bom.gravarAnotacao;
    await e.responder(id, "Por quê?");
    expect(bom.gravarAnotacao).toHaveBeenCalledWith(id, corpo);  // nunca chegou ao servidor: vai com o alvo inteiro
    expect([e.naoSalvo.has(id), e.erro]).toEqual([false, null]);
  });

  it("403 vira aviso de recarregar", async () => {
    const { e } = await aberto(sessao(), new ErroApi("origem ou token inválido", undefined, 403));
    await e.anotar(corpo);
    expect(e.erro).toBe("Esta página é de uma rodada anterior. Recarregue.");
    expect(e.anotacoes).toHaveLength(1);
    expect(e.naoSalvo.has(e.anotacoes[0].id)).toBe(true);
    await e.aprovar("a");
    expect(e.erro).toBe("Esta página é de uma rodada anterior. Recarregue.");
  });
});

describe("envio e espera", () => {
  it("enviar grava antes o rascunho do comentário geral e vai para enviado", async () => {
    const { a, e } = await aberto(sessao());
    e.rascunhoGeral = "geral";
    await e.enviar();
    expect(a.gravarGeral).toHaveBeenCalledWith("geral");
    expect(a.enviar).toHaveBeenCalledTimes(1);
    expect(e.tela).toBe("enviado");
  });

  it("falha no envio fica onde está", async () => {
    const { e } = await aberto(sessao(), new Error("rede"));
    e.abrirResumo();
    await e.enviar();
    expect([e.tela, e.erro]).toEqual(["resumo", "Não enviou: rede"]);
  });

  it("voltar sai do resumo", async () => {
    const { e } = await aberto(sessao());
    e.abrirResumo();
    expect(e.tela).toBe("resumo");
    e.voltar();
    expect(e.tela).toBe("documento");
  });

  async function esperando(respostas: (() => Promise<{ rodada: number; pasta: string }>)[]) {
    vi.useFakeTimers();
    const a = api(sessao());
    let i = 0;
    a.pulso = vi.fn(() => respostas[Math.min(i++, respostas.length - 1)]());
    const recarregar = vi.fn();
    const e = criarEstado(a, recarregar);
    await e.carregar();
    const parar = e.esperarVersao();
    return { a, recarregar, parar };
  }
  const pulso = (rodada: number, pasta = "/tmp/s") => async () => ({ rodada, pasta });
  const fora = async () => {
    throw new Error("o review não responde");
  };

  it("recarrega quando o pulso traz rodada maior na mesma pasta, e para de consultar", async () => {
    const { a, recarregar } = await esperando([fora, pulso(1), pulso(2)]);
    await vi.advanceTimersByTimeAsync(1500);
    await vi.advanceTimersByTimeAsync(1500);
    expect(recarregar).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1500);
    expect(recarregar).toHaveBeenCalledTimes(1);
    expect(a.pulso).toHaveBeenCalledWith("/tmp/s");
    await vi.advanceTimersByTimeAsync(6000);
    expect(a.pulso).toHaveBeenCalledTimes(3);
  });

  it("ignora o pulso de outra pasta", async () => {
    const { recarregar } = await esperando([pulso(2, "/tmp/outra")]);
    await vi.advanceTimersByTimeAsync(4500);
    expect(recarregar).not.toHaveBeenCalled();
  });

  it("para quando mandam parar", async () => {
    const { a, parar } = await esperando([pulso(1)]);
    await vi.advanceTimersByTimeAsync(1500);
    parar();
    await vi.advanceTimersByTimeAsync(6000);
    expect(a.pulso).toHaveBeenCalledTimes(1);
  });
});
