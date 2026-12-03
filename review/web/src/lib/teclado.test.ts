import { describe, expect, it } from "vitest";
import { acaoDaTecla, type Contexto } from "./teclado";

const livre: Contexto = { emCampo: false, galeria: false, modal: false, resumo: false };
const t = (key: string, mod: Partial<{ ctrlKey: boolean; altKey: boolean; metaKey: boolean; shiftKey: boolean }> = {}) => ({
  key,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  shiftKey: false,
  ...mod,
});

describe("acaoDaTecla", () => {
  it.each([
    ["j", "proxima"],
    ["J", "proxima"],
    ["k", "anterior"],
    ["a", "aprovar"],
    ["A", "aprovar"],
    ["e", "evidencia"],
    ["r", "resumo"],
    ["Escape", "esc"],
  ])("lendo: %s → %s", (key, acao) => {
    expect(acaoDaTecla(t(key), livre)).toBe(acao);
  });

  it.each(["m", "p", "1", "9", "x", "Enter", " ", "ArrowRight", "ArrowLeft", "c", "q", "d", "l", "g"])("lendo: %s não faz nada", (key) => {
    expect(acaoDaTecla(t(key), livre)).toBeNull();
  });

  it.each([
    ["c", "comentar"],
    ["C", "comentar"],
    ["q", "perguntar"],
    ["d", "riscar"],
    ["l", "joinha"],
  ])("com seleção: %s → %s", (key, acao) => {
    expect(acaoDaTecla(t(key), { ...livre, selecao: true })).toBe(acao);
    expect(acaoDaTecla(t(key), { ...livre, galeria: true, selecao: true })).toBe(acao);
    expect(acaoDaTecla(t(key), { ...livre, modal: true, selecao: true })).toBe(acao);
  });

  it("setas trocam a evidência na galeria e o arquivo no modal", () => {
    expect(acaoDaTecla(t("ArrowRight"), { ...livre, galeria: true })).toBe("slideProximo");
    expect(acaoDaTecla(t("ArrowLeft"), { ...livre, galeria: true })).toBe("slideAnterior");
    expect(acaoDaTecla(t("ArrowRight"), { ...livre, modal: true })).toBe("arquivoProximo");
    expect(acaoDaTecla(t("ArrowLeft"), { ...livre, modal: true })).toBe("arquivoAnterior");
  });

  it("G marca região só na galeria", () => {
    expect(acaoDaTecla(t("g"), { ...livre, galeria: true })).toBe("regiao");
    expect(acaoDaTecla(t("g"), { ...livre, modal: true })).toBeNull();
  });

  // Galeria e modal cobrem a leitura: aprovar ou trocar de seção sem ver o texto seria um engano.
  it.each(["a", "j", "k", "e", "r"])("com a leitura coberta, %s não faz nada", (key) => {
    expect(acaoDaTecla(t(key), { ...livre, galeria: true })).toBeNull();
    expect(acaoDaTecla(t(key), { ...livre, modal: true })).toBeNull();
  });

  it.each(["a", "j", "k", "e", "r", "c", "q", "d", "l", "g", "ArrowRight"])("em campo de texto, %s não faz nada", (key) => {
    expect(acaoDaTecla(t(key), { ...livre, emCampo: true, selecao: true, galeria: true })).toBeNull();
  });

  it("em campo de texto, Esc e Ctrl+Enter passam", () => {
    const ctx = { ...livre, emCampo: true };
    expect(acaoDaTecla(t("Escape"), ctx)).toBe("esc");
    expect(acaoDaTecla(t("Enter", { ctrlKey: true }), ctx)).toBe("ctrlEnter");
    expect(acaoDaTecla(t("Enter", { metaKey: true }), ctx)).toBe("ctrlEnter");
    expect(acaoDaTecla(t("Enter"), ctx)).toBeNull();
  });

  it("no Resumo só Esc e Ctrl+Enter", () => {
    const ctx = { ...livre, resumo: true };
    expect(acaoDaTecla(t("Escape"), ctx)).toBe("esc");
    expect(acaoDaTecla(t("Enter", { ctrlKey: true }), ctx)).toBe("ctrlEnter");
    for (const key of ["a", "j", "k", "r", "e"]) expect(acaoDaTecla(t(key), ctx)).toBeNull();
  });

  it.each(["ctrlKey", "altKey", "metaKey"] as const)("com %s a tecla é do navegador", (mod) => {
    for (const key of ["a", "j", "r", "c", "l"]) expect(acaoDaTecla(t(key, { [mod]: true }), { ...livre, selecao: true })).toBeNull();
  });
});
