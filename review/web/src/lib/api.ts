// Fala com server.py. Escrita leva o token que o servidor injeta na página.
import type { Anotacao, Api, Hunk, SessaoApi, Veredito } from "./tipos";

export class ErroApi extends Error {
  /** `status` 0: o servidor não respondeu. 403 na escrita: o token é de outra subida do servidor. */
  constructor(mensagem: string, public campo?: string, public status = 0) {
    super(mensagem);
  }
}

function token(): string {
  return document.querySelector<HTMLMetaElement>('meta[name="review-token"]')?.content ?? "";
}

async function pedir<T>(metodo: string, caminho: string, corpo?: unknown): Promise<T> {
  let r: Response;
  try {
    r = await fetch(caminho, {
      method: metodo,
      headers: metodo === "GET" ? {} : { "Content-Type": "application/json", "X-Review-Token": token() },
      body: corpo === undefined ? undefined : JSON.stringify(corpo),
    });
  } catch {
    throw new ErroApi("o review não responde (o processo foi encerrado?)");
  }
  const dados = await r.json().catch(() => ({}));
  if (!r.ok) throw new ErroApi(dados.erro ?? `HTTP ${r.status}`, dados.campo, r.status);
  return dados as T;
}

const rota = (recurso: string, id: string) => `/api/${recurso}/${encodeURIComponent(id)}`;
const nada = async (p: Promise<unknown>): Promise<void> => void (await p);

export const api: Api = {
  carregarSessao: () => pedir<SessaoApi>("GET", "/api/sessao"),
  aprovarSecao: (id) => pedir<{ em: string }>("PUT", rota("secoes", id), {}),
  desaprovarSecao: (id) => nada(pedir("DELETE", rota("secoes", id))),
  gravarAnotacao: (id, corpo) => pedir<Anotacao>("PUT", rota("anotacoes", id), corpo),
  removerAnotacao: (id) => nada(pedir("DELETE", rota("anotacoes", id))),
  decidir: (id, corpo) => pedir<{ em: string }>("PUT", rota("decisoes", id), corpo),
  desfazerDecisao: (id) => nada(pedir("DELETE", rota("decisoes", id))),
  gravarGeral: (texto) => nada(pedir("PUT", "/api/geral", { texto })),
  enviar: () => pedir<{ veredito: Veredito }>("POST", "/api/enviar", {}),
  arquivo: (caminho) => pedir<{ caminho: string; hunks: Hunk[] }>("GET", `/api/arquivo?caminho=${encodeURIComponent(caminho)}`),
  pulso: (pasta) => pedir<{ rodada: number; pasta: string }>("GET", `/api/pulso?pasta=${encodeURIComponent(pasta)}`),
};
