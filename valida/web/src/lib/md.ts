import DOMPurify from "dompurify";
import { marked } from "marked";

// Link http(s) abre em outra aba; link relativo vira texto (molde orq/web/src/lib/md.ts).
DOMPurify.addHook("afterSanitizeAttributes", (node) => {
  if (node.tagName !== "A") return;
  if (/^https?:\/\//.test(node.getAttribute("href") ?? "")) {
    node.setAttribute("target", "_blank");
    node.setAttribute("rel", "noopener noreferrer");
  } else {
    node.removeAttribute("href");
  }
});

// O contexto é escrito por agente: nunca entra na página sem sanitizar.
export function md(texto: string | null | undefined): string {
  if (!texto) return "";
  return DOMPurify.sanitize(marked.parse(texto, { async: false, gfm: true }) as string, {
    FORBID_TAGS: ["img", "style", "form", "iframe"],
  });
}
