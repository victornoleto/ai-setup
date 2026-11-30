import { describe, expect, it, vi } from "vitest";
import { criarEstado } from "./estado.svelte";
import type { Anotacao, Api, Resposta, SessaoApi } from "./tipos";

function sessao(respostas: Record<string, Resposta> = {}): SessaoApi {
  const v = (id: string) => ({ id, grupo: "g", tipo: "validar" as const, titulo: id, contexto: "c" });
  return {
    titulo: "T",
    pasta: "/tmp/s",
    rodada: 1,
    grupos: [{ id: "g", nome: "G" }],
    itens: [
      v("a"),
      v("b"),
      v("c"),
      { id: "d", grupo: "g", tipo: "decidir", titulo: "d", contexto: "c", opcoes: [{ id: "x", rotulo: "X", recomendada: true }, { id: "y", rotulo: "Y" }] },
    ],
    respostas,
  };
}

function api(s: SessaoApi, falhar = false): Api {
  return {
    carregarSessao: vi.fn(async () => s),
    gravar: vi.fn(async () => {
      if (falhar) throw new Error("rede");
      return { em: "2026-11-23T21:04:00-03:00" };
    }),
    apagar: vi.fn(async () => {}),
    enviar: vi.fn(async () => {}),
    gravarGeral: vi.fn(async () => {}),
  };
}

const r = (estado: Resposta["estado"]): Resposta => ({ estado, em: "2026-11-23T20:00:00-03:00", rodada: 1 });

describe("estado", () => {
  it("abre no primeiro pendente", async () => {
    const e = criarEstado(api(sessao({ a: r("aprovado") })));
    await e.carregar();
    expect(e.atualId).toBe("b");
    expect(e.tela).toBe("itens");
  });

  it("sem pendentes abre o resumo", async () => {
    const e = criarEstado(api(sessao({ a: r("aprovado"), b: r("aprovado"), c: r("mudanca"), d: r("decidido") })));
    await e.carregar();
    expect(e.tela).toBe("resumo");
  });

  it("responder grava, marca salvo e avança ao próximo pendente", async () => {
    const a = api(sessao({ b: r("aprovado") }));
    const e = criarEstado(a);
    await e.carregar();
    await e.responder("a", { estado: "aprovado" });
    expect(a.gravar).toHaveBeenCalledWith("a", { estado: "aprovado" });
    expect(e.respostas.a.estado).toBe("aprovado");
    expect(e.salvoEm).toBe("2026-11-23T21:04:00-03:00");
    expect(e.atualId).toBe("c");
  });

  it("último pendente respondido abre o resumo", async () => {
    const e = criarEstado(api(sessao({ a: r("aprovado"), b: r("aprovado"), c: r("aprovado") })));
    await e.carregar();
    expect(e.atualId).toBe("d");
    await e.responder("d", { estado: "decidido", opcao: "x" });
    expect(e.tela).toBe("resumo");
  });

  it("pulado da rodada anterior é pendente", async () => {
    const s = sessao({ a: { ...r("pulado"), rodada: 1 }, b: r("aprovado") });
    s.rodada = 2;
    const e = criarEstado(api(s));
    await e.carregar();
    expect(e.pendentes()).toEqual(["a", "c", "d"]);
    expect(e.atualId).toBe("a");
    expect(e.puladoAntes("a")).toBe(true);
  });

  it("pulado da mesma rodada (página recarregada) não volta", async () => {
    const e = criarEstado(api(sessao({ a: r("pulado") })));
    await e.carregar();
    expect(e.pendentes()).toEqual(["b", "c", "d"]);
    expect(e.puladoAntes("a")).toBe(false);
  });

  it("pular nesta rodada tira da fila de pendentes", async () => {
    const e = criarEstado(api(sessao()));
    await e.carregar();
    await e.responder("a", { estado: "pulado" });
    expect(e.pendentes()).toEqual(["b", "c", "d"]);
    expect(e.atualId).toBe("b");
  });

  it("falha na api marca não salvo e não avança", async () => {
    const e = criarEstado(api(sessao(), true));
    await e.carregar();
    await e.responder("a", { estado: "aprovado" });
    expect(e.naoSalvo.has("a")).toBe(true);
    expect(e.atualId).toBe("a");
    expect(e.erro).toContain("rede");
    expect(e.respostas.a).toBeUndefined();
  });

  it("progresso por estado", async () => {
    const e = criarEstado(api(sessao({ a: r("aprovado"), b: r("mudanca"), c: r("pulado") })));
    await e.carregar();
    expect(e.progresso).toEqual({
      total: 4,
      respondidos: 2,
      faltando: 1,
      porEstado: { aprovado: 1, mudanca: 1, pulado: 1, decidido: 0 },
    });
  });

  it("navegação proximo/anterior para nas pontas", async () => {
    const e = criarEstado(api(sessao()));
    await e.carregar();
    e.anterior();
    expect(e.atualId).toBe("a");
    e.ir("d");
    e.proximo();
    expect(e.atualId).toBe("d");
    e.anterior();
    expect(e.atualId).toBe("c");
  });

  it("segunda resposta antes da primeira confirmar é ignorada", async () => {
    const a = api(sessao());
    const e = criarEstado(a);
    await e.carregar();
    const p1 = e.responder("a", { estado: "aprovado" });
    const p2 = e.responder("a", { estado: "aprovado" });
    expect(await p2).toBe(false);
    await p1;
    expect(a.gravar).toHaveBeenCalledTimes(1);
    expect(e.atualId).toBe("b");
  });

  it("enviar chama a api e muda a tela", async () => {
    const a = api(sessao());
    const e = criarEstado(a);
    await e.carregar();
    await e.enviar();
    expect(a.enviar).toHaveBeenCalled();
    expect(e.tela).toBe("enviado");
  });

  describe("anotações", () => {
    const an = (id: string, extra: Partial<Anotacao> = {}): Anotacao => ({ id, alvo: "contexto", tipo: "comentario", trecho: "t", texto: "x", ...extra });

    it("carrega as anotações salvas", async () => {
      const e = criarEstado(api(sessao({ a: { ...r("mudanca"), anotacoes: [an("a1")] } })));
      await e.carregar();
      expect(e.anotacoesDe("a").map((x) => x.id)).toEqual(["a1"]);
    });

    it("anotar item sem resposta grava mudança e não navega", async () => {
      const a = api(sessao());
      const e = criarEstado(a);
      await e.carregar();
      await e.anotar("a", an("a1"));
      expect(a.gravar).toHaveBeenCalledWith("a", { estado: "mudanca", texto: "", opcao: null, anotacoes: [an("a1")] });
      expect(e.estadoDe("a")).toBe("mudanca");
      expect(e.atualId).toBe("a");
    });

    it("anotar item aprovado mantém aprovado", async () => {
      const a = api(sessao({ a: r("aprovado") }));
      const e = criarEstado(a);
      await e.carregar();
      await e.anotar("a", an("a1"));
      expect(a.gravar).toHaveBeenCalledWith("a", expect.objectContaining({ estado: "aprovado", anotacoes: [an("a1")] }));
    });

    it("responder leva as anotações junto", async () => {
      const a = api(sessao());
      const e = criarEstado(a);
      await e.carregar();
      await e.anotar("a", an("a1"));
      await e.responder("a", { estado: "aprovado" });
      expect(a.gravar).toHaveBeenLastCalledWith("a", { estado: "aprovado", anotacoes: [an("a1")] });
      expect(e.respostas.a.anotacoes).toEqual([an("a1")]);
    });

    it("editar troca o texto; remover a última de uma mudança sem texto apaga a resposta", async () => {
      const a = api(sessao());
      const e = criarEstado(a);
      await e.carregar();
      await e.anotar("a", an("a1"));
      await e.editarAnotacao("a", "a1", "novo");
      expect(e.anotacoesDe("a")[0].texto).toBe("novo");
      await e.removerAnotacao("a", "a1");
      expect(a.apagar).toHaveBeenCalledWith("a");
      expect(e.respostas.a).toBeUndefined();
      expect(e.anotacoesDe("a")).toEqual([]);
    });

    it("enviar grava antes o rascunho do comentário geral", async () => {
      const a = api(sessao());
      const e = criarEstado(a);
      await e.carregar();
      e.rascunhoGeral = "nota final";
      await e.enviar();
      expect(a.gravarGeral).toHaveBeenCalledWith("nota final");
      expect(a.enviar).toHaveBeenCalled();
    });

    it("comentário geral carrega e grava", async () => {
      const s = { ...sessao(), comentario_geral: "antes" };
      const a = api(s);
      const e = criarEstado(a);
      await e.carregar();
      expect(e.comentarioGeral).toBe("antes");
      await e.gravarGeral("depois");
      expect(a.gravarGeral).toHaveBeenCalledWith("depois");
      expect(e.comentarioGeral).toBe("depois");
    });
  });
});
