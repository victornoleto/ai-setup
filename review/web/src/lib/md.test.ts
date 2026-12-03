// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { md } from "./md";

function dom(texto: string): HTMLElement {
  const d = document.createElement("div");
  d.innerHTML = md(texto);
  return d;
}

describe("md: links", () => {
  it("link de código vira botão com caminho e linha, sem href", () => {
    const a = dom("veja [letf-url.ts:4-9](web/src/app/calc/letf-url.ts:4-9).").querySelector("a")!;
    expect(a.className).toBe("link-codigo");
    expect(a.getAttribute("role")).toBe("button");
    expect(a.getAttribute("tabindex")).toBe("0");
    expect(a.dataset.caminho).toBe("web/src/app/calc/letf-url.ts");
    expect(a.dataset.linha).toBe("4-9");
    expect(a.hasAttribute("href")).toBe(false);
    expect(a.textContent).toBe("letf-url.ts:4-9");
  });

  it("arquivo na raiz com linha não é confundido com esquema de URL", () => {
    const a = dom("[m](Makefile:3)").querySelector("a")!;
    expect([a.dataset.caminho, a.dataset.linha]).toEqual(["Makefile", "3"]);
  });

  it("sem linha, só o caminho", () => {
    const a = dom("[guia](docs/calculadoras.md)").querySelector("a")!;
    expect(a.dataset.caminho).toBe("docs/calculadoras.md");
    expect(a.hasAttribute("data-linha")).toBe(false);
  });

  it("caminho com espaço, na forma <…>", () => {
    const a = dom("[g](<docs/guia rapido.md:3>)").querySelector("a")!;
    expect([a.dataset.caminho, a.dataset.linha]).toEqual(["docs/guia rapido.md", "3"]);
  });

  it("http(s) abre em outra aba", () => {
    const a = dom("[site](https://example.com/a?b=1)").querySelector("a")!;
    expect(a.getAttribute("href")).toBe("https://example.com/a?b=1");
    expect(a.getAttribute("target")).toBe("_blank");
    expect(a.getAttribute("rel")).toBe("noopener noreferrer");
    expect(a.hasAttribute("data-caminho")).toBe(false);
  });

  it("link de seção fica na página", () => {
    const a = dom("[Resumo](#resumo)").querySelector("a")!;
    expect(a.className).toBe("link-secao");
    expect(a.getAttribute("href")).toBe("#resumo");
    expect(a.hasAttribute("target")).toBe(false);
  });

  it.each([
    "[x](javascript:alert(1))",
    "[x](/etc/passwd)",
    "[x](../fora.md)",
    "[x](a/../../fora.md:2)",
    "[x](a\\b.md)",
    "[x](a.md:0)",
    "[x](a.md:9-3)",
    "[x](mailto:a@b.c)",
  ])("destino que não é http, seção nem caminho do repositório vira texto: %s", (texto) => {
    const d = dom(texto);
    expect(d.querySelector("a")).toBeNull();
    expect(d.textContent).toContain("x");
  });

  it("título do link não vira atributo", () => {
    const a = dom('[x](a.md:1 "t")').querySelector("a")!;
    expect(a.hasAttribute("title")).toBe(false);
    expect(a.dataset.caminho).toBe("a.md");
  });
});

describe("md: html escrito pelo agente", () => {
  it("âncora crua não vira link de código com caminho fora do repositório", () => {
    const d = dom('<a class="link-codigo" role="button" data-caminho="../../etc/passwd" data-linha="1">x</a>');
    const a = d.querySelector("a");
    expect(a?.dataset.caminho).toBeUndefined();
    expect(a?.className ?? "").not.toContain("link-codigo");
  });

  it("âncora crua com javascript: perde o href", () => {
    const a = dom('<a href="javascript:alert(1)">x</a>').querySelector("a");
    expect(a?.hasAttribute("href") ?? false).toBe(false);
  });

  it("tira script, imagem, estilo, formulário e iframe", () => {
    const d = dom('<script>alert(1)</script><img src=x onerror=alert(1)><style>p{}</style><form><input></form><iframe src="x"></iframe>ok');
    expect(d.querySelector("script, img, style, form, iframe")).toBeNull();
    expect(d.textContent).toContain("ok");
  });

  // O documento não pode se passar pela interface: sem estilo, classe ou id próprios, sem controle de formulário.
  it("tira style, class, id e name do html cru", () => {
    const d = dom('<div style="position:fixed;inset:0" class="btn pri" id="app" name="x">Tudo aprovado</div>');
    const div = d.querySelector("div")!;
    expect([...div.attributes].map((a) => a.name)).toEqual([]);
    expect(div.textContent).toBe("Tudo aprovado");
  });

  it("tira botão, campo de texto e seleção", () => {
    const d = dom('<button>Aprovar entrega</button><textarea>x</textarea><select><option>a</option></select><input type="text" value="x">fim');
    expect(d.querySelector("button, textarea, select, input")).toBeNull();
    expect(d.textContent).toContain("fim");
  });

  it("lista de tarefas mantém a caixa, desligada", () => {
    const caixa = dom("- [x] feito\n- [ ] falta").querySelectorAll("input");
    expect(caixa).toHaveLength(2);
    expect([...caixa].every((c) => c.type === "checkbox" && c.disabled)).toBe(true);
    expect(dom('<input type="checkbox" onclick="alert(1)" name="x">').querySelector("input")!.disabled).toBe(true);
  });

  it("bloco de código e tabela passam", () => {
    const d = dom("```ts\nconst a = 1 < 2;\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |");
    expect(d.querySelector("pre code")!.textContent).toBe("const a = 1 < 2;\n");
    expect(d.querySelectorAll("td")).toHaveLength(2);
  });

  it("nada de manipulador de evento", () => {
    expect(md('<p onclick="alert(1)">x</p>')).not.toContain("onclick");
  });

  it("texto vazio devolve vazio", () => {
    expect(md(null)).toBe("");
    expect(md("")).toBe("");
  });
});
