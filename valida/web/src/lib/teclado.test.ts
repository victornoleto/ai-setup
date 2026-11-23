import { describe, expect, it } from "vitest";
import { acaoDaTecla, type Contexto } from "./teclado";

const livre: Contexto = { emCampo: false, lightbox: false, resumo: false };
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
    ["a", "aprovar"],
    ["A", "aprovar"],
    ["m", "focarCampo"],
    ["p", "pular"],
    ["j", "proximo"],
    ["ArrowRight", "proximo"],
    ["k", "anterior"],
    ["ArrowLeft", "anterior"],
    ["e", "evidencia"],
    ["r", "resumo"],
    ["Escape", "esc"],
  ])("%s → %s", (key, acao) => {
    expect(acaoDaTecla(t(key), livre)).toBe(acao);
  });

  it("números escolhem opção de 1 a 9", () => {
    expect(acaoDaTecla(t("3"), livre)).toEqual({ opcao: 3 });
    expect(acaoDaTecla(t("9"), livre)).toEqual({ opcao: 9 });
    expect(acaoDaTecla(t("0"), livre)).toBeNull();
  });

  it("Ctrl+Enter", () => {
    expect(acaoDaTecla(t("Enter", { ctrlKey: true }), livre)).toBe("ctrlEnter");
    expect(acaoDaTecla(t("Enter", { metaKey: true }), livre)).toBe("ctrlEnter");
    expect(acaoDaTecla(t("Enter"), livre)).toBeNull();
  });

  it("dentro do campo só Esc e Ctrl+Enter passam", () => {
    const campo = { ...livre, emCampo: true };
    for (const k of ["a", "m", "p", "j", "k", "1", "e", "r", "ArrowRight"]) expect(acaoDaTecla(t(k), campo)).toBeNull();
    expect(acaoDaTecla(t("Escape"), campo)).toBe("esc");
    expect(acaoDaTecla(t("Enter", { ctrlKey: true }), campo)).toBe("ctrlEnter");
  });

  it("modificadores passam direto para o navegador", () => {
    expect(acaoDaTecla(t("r", { ctrlKey: true }), livre)).toBeNull();
    expect(acaoDaTecla(t("a", { metaKey: true }), livre)).toBeNull();
    expect(acaoDaTecla(t("j", { altKey: true }), livre)).toBeNull();
  });

  it("no lightbox só setas, J/K e Esc", () => {
    const lb = { ...livre, lightbox: true };
    expect(acaoDaTecla(t("ArrowRight"), lb)).toBe("proximo");
    expect(acaoDaTecla(t("ArrowLeft"), lb)).toBe("anterior");
    expect(acaoDaTecla(t("Escape"), lb)).toBe("esc");
    expect(acaoDaTecla(t("a"), lb)).toBeNull();
    expect(acaoDaTecla(t("r"), lb)).toBeNull();
  });

  it("no resumo só Esc e Ctrl+Enter", () => {
    const rs = { ...livre, resumo: true };
    expect(acaoDaTecla(t("Escape"), rs)).toBe("esc");
    expect(acaoDaTecla(t("Enter", { ctrlKey: true }), rs)).toBe("ctrlEnter");
    expect(acaoDaTecla(t("a"), rs)).toBeNull();
    expect(acaoDaTecla(t("j"), rs)).toBeNull();
  });
});
