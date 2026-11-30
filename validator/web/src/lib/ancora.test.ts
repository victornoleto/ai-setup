import { describe, expect, it } from "vitest";
import { ancoraDe, rangeDe } from "./ancora";

function raiz(html: string): HTMLElement {
  const d = document.createElement("div");
  d.innerHTML = html;
  document.body.append(d);
  return d;
}

describe("âncora", () => {
  it("ida e volta através de vários nós", () => {
    const d = raiz("<p>Olá <b>mundo</b> bonito</p><p>fim</p>");
    const b = d.querySelector("b")!.firstChild!;
    const r = document.createRange();
    r.setStart(b, 2);
    r.setEnd(d.querySelectorAll("p")[0].lastChild!, 4);
    const a = ancoraDe(d, r);
    expect(a).toEqual({ de: 6, ate: 13 });
    expect(rangeDe(d, a.de, a.ate)!.toString()).toBe("ndo bon");
  });

  it("texto mudou: procura o trecho; sem ele, null", () => {
    const d = raiz("<p>abc trecho xyz</p>");
    expect(rangeDe(d, 0, 6, "trecho")!.toString()).toBe("trecho");
    expect(rangeDe(d, 0, 3, "sumiu")).toBeNull();
  });
});
