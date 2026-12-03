// Âncora de texto sem mexer no DOM: deslocamento em caracteres dentro do textContent do alvo.
// Desenho com a CSS Custom Highlight API (::highlight), que não envolve o texto em <mark>.

function textos(raiz: Node): Text[] {
  const w = document.createTreeWalker(raiz, NodeFilter.SHOW_TEXT);
  const out: Text[] = [];
  for (let n = w.nextNode(); n; n = w.nextNode()) out.push(n as Text);
  return out;
}

/** Deslocamento de (no, offset) no textContent de `raiz`. */
function deslocamento(raiz: Node, no: Node, offset: number): number {
  const r = document.createRange();
  r.selectNodeContents(raiz);
  r.setEnd(no, offset);
  return r.toString().length;
}

export function ancoraDe(raiz: Node, range: Range): { de: number; ate: number } {
  return { de: deslocamento(raiz, range.startContainer, range.startOffset), ate: deslocamento(raiz, range.endContainer, range.endOffset) };
}

/** Range de [de, ate) no textContent de `raiz`; null se o texto mudou e o trecho não está lá. */
export function rangeDe(raiz: Node, de: number, ate: number, trecho?: string): Range | null {
  const total = raiz.textContent ?? "";
  if (trecho !== undefined && total.slice(de, ate) !== trecho) {
    const i = total.indexOf(trecho);
    if (i < 0 || !trecho) return null;
    [de, ate] = [i, i + trecho.length];
  }
  if (de >= ate || ate > total.length) return null;
  const r = document.createRange();
  let pos = 0;
  let inicio = false;
  for (const t of textos(raiz)) {
    const fim = pos + t.length;
    if (!inicio && de < fim) {
      r.setStart(t, de - pos);
      inicio = true;
    }
    if (inicio && ate <= fim) {
      r.setEnd(t, ate - pos);
      return r;
    }
    pos = fim;
  }
  return null;
}
