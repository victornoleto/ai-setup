// Markdown do review.md → HTML. O texto é escrito por agente: nunca entra na página sem sanitizar, e não pode se
// passar pela interface (sem estilo, classe, id ou controle de formulário próprios).
import DOMPurify from "dompurify";
import { Marked } from "marked";

const CODIGO_RE = /^([^:]+)(?::(\d+)(?:-(\d+))?)?$/;
const SECAO_RE = /^#[a-z0-9-]+$/;
const HTTP_RE = /^https?:\/\//;

export type LinkCodigo = { caminho: string; linha?: string };

/** `caminho[:linha[-linha]]` dentro do repositório, ou null. Espelha documento.py (LINK_CODIGO_RE e a conferência). */
export function linkCodigo(destino: string): LinkCodigo | null {
  const m = CODIGO_RE.exec(destino);
  if (!m) return null;
  const [, caminho, de, ate] = m;
  if (caminho.startsWith("/") || caminho.includes("\\") || caminho.split("/").includes("..")) return null;
  if (de && !(Number(de) >= 1 && Number(de) <= Number(ate ?? de))) return null;
  return de ? { caminho, linha: ate ? `${de}-${ate}` : de } : { caminho };
}

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// O link de código não pode passar pelo href: "Makefile:3" parece um esquema de URL e seria cortado na sanitização.
// O renderer só marca (data-caminho); classe, papel e foco entram no gancho abaixo, depois de conferir de novo.
const marked = new Marked({
  gfm: true,
  renderer: {
    link({ href, tokens }) {
      const texto = this.parser.parseInline(tokens);
      if (HTTP_RE.test(href)) return `<a href="${esc(href)}">${texto}</a>`;
      let destino = href;
      try {
        destino = decodeURI(href);
      } catch {
        /* % solto: fica como veio */
      }
      if (SECAO_RE.test(destino)) return `<a href="${esc(destino)}">${texto}</a>`;
      const c = linkCodigo(destino);
      if (!c) return texto;
      return `<a data-caminho="${esc(c.caminho)}"${c.linha ? ` data-linha="${c.linha}"` : ""}>${texto}</a>`;
    },
  },
});

DOMPurify.addHook("afterSanitizeAttributes", (node) => {
  if (node.tagName === "INPUT") {
    // Só a caixa da lista de tarefas, sempre desligada.
    if (node.getAttribute("type") !== "checkbox") return node.remove();
    for (const a of [...node.attributes]) if (a.name !== "type" && a.name !== "checked") node.removeAttribute(a.name);
    node.setAttribute("disabled", "");
    return;
  }
  if (node.tagName !== "A") return;
  const href = node.getAttribute("href") ?? "";
  const caminho = node.getAttribute("data-caminho");
  const linha = node.getAttribute("data-linha");
  const c = caminho === null || href ? null : linkCodigo(linha ? `${caminho}:${linha}` : caminho);
  if (c && c.caminho === caminho && (c.linha ?? null) === linha) {
    node.setAttribute("class", "link-codigo");
    node.setAttribute("role", "button");
    node.setAttribute("tabindex", "0");
    return;
  }
  for (const a of ["data-caminho", "data-linha", "role", "tabindex"]) node.removeAttribute(a);
  if (HTTP_RE.test(href)) {
    node.setAttribute("target", "_blank");
    node.setAttribute("rel", "noopener noreferrer");
  } else if (SECAO_RE.test(href)) {
    node.setAttribute("class", "link-secao");
  } else {
    node.removeAttribute("href");
  }
});

export function md(texto: string | null | undefined): string {
  if (!texto) return "";
  return DOMPurify.sanitize(marked.parse(texto, { async: false }) as string, {
    FORBID_TAGS: ["img", "style", "form", "iframe", "button", "textarea", "select", "option", "dialog"],
    FORBID_ATTR: ["style", "class", "id", "name"],
  });
}
