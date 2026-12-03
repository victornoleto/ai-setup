import { describe, expect, it } from "vitest";
import { aberto, estadoSelo, vereditoDe } from "./regras";
import type { Anotacao, Bloco, Decisao, Mensagem, Secao, TipoAnotacao } from "./tipos";

const dono: Mensagem = { de: "dono", texto: "x", rodada: 1, em: "" };
const agente: Mensagem = { de: "agente", texto: "y", rodada: 2, em: "", estado: "feito" };
const an = (tipo: TipoAnotacao, conversa: Mensagem[] = [dono]): Anotacao => ({ id: "a", tipo, secao: "s1", bloco: 0, arquivo: null, conversa });
const decidir: Bloco = { tipo: "decidir", id: "d1", pergunta: "P?", contexto: "", opcoes: [{ id: "x", rotulo: "X" }, { id: "y", rotulo: "Y" }] };
const sec = (id: string, extra: Partial<Secao> = {}): Secao => ({
  id, titulo: id, hash: "h", estado: "aprovada", mudou: false, nova: false, subtitulos: [], blocos: [{ tipo: "md", texto: "t" }], ...extra,
});
const resposta: Decisao = { opcao: "x", texto: "", em: "", rodada: 1 };

describe("aberto", () => {
  it.each<[TipoAnotacao, Mensagem[], boolean]>([
    ["comentario", [dono], true],
    ["pergunta", [dono], true],
    ["riscar", [], true],
    ["riscar", [dono], true],
    ["comentario", [dono, agente], false],
    ["pergunta", [dono, agente], false],
    ["riscar", [agente], false],
    ["comentario", [dono, agente, dono], true],
    ["joinha", [], false],
    ["joinha", [dono], false],
  ])("%s com %j → %s", (tipo, conversa, esperado) => {
    expect(aberto(an(tipo, conversa))).toBe(esperado);
  });
});

describe("vereditoDe", () => {
  const tudo = [sec("s1"), sec("s2", { blocos: [decidir] })];

  it("aprovada: toda seção aprovada, nenhum pedido aberto, toda decisão respondida", () => {
    expect(vereditoDe(tudo, [], { d1: resposta })).toBe("aprovada");
    expect(vereditoDe(tudo, [an("joinha")], { d1: resposta })).toBe("aprovada");
    expect(vereditoDe(tudo, [an("comentario", [dono, agente])], { d1: resposta })).toBe("aprovada");
  });

  it("mudancas: há pedido aberto, mesmo com tudo aprovado", () => {
    expect(vereditoDe(tudo, [an("comentario")], { d1: resposta })).toBe("mudancas");
    expect(vereditoDe(tudo, [an("riscar", [])], { d1: resposta })).toBe("mudancas");
    expect(vereditoDe([sec("s1", { estado: "pendente" })], [an("pergunta")], {})).toBe("mudancas");
  });

  it("pendente: seção sem aprovar ou decisão sem resposta", () => {
    expect(vereditoDe([sec("s1"), sec("s2", { estado: "pendente" })], [], {})).toBe("pendente");
    expect(vereditoDe(tudo, [], {})).toBe("pendente");
  });

  it("a decisão da abertura também conta", () => {
    expect(vereditoDe([sec("s1")], [], {}, [decidir])).toBe("pendente");
    expect(vereditoDe([sec("s1")], [], { d1: resposta }, [decidir])).toBe("aprovada");
  });
});

describe("estadoSelo", () => {
  it.each<[Partial<Secao>, string]>([
    [{ estado: "pendente" }, "espera"],
    [{ estado: "aprovada" }, "aprovada"],
    [{ estado: "pendente", mudou: true }, "mudou"],
    [{ estado: "pendente", nova: true }, "nova"],
    [{ estado: "aprovada", mudou: true }, "aprovada"],
    [{ estado: "aprovada", nova: true }, "aprovada"],
  ])("%j → %s", (extra, esperado) => {
    expect(estadoSelo(sec("s", extra))).toBe(esperado);
  });
});
