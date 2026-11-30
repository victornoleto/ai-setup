// Fala com server.py. Escrita leva o token que o servidor injeta na página.
import type { Api, CorpoResposta, SessaoApi } from "./tipos";

export class ErroApi extends Error {
  constructor(mensagem: string, public campo?: string) {
    super(mensagem);
  }
}

function token(): string {
  return document.querySelector<HTMLMetaElement>('meta[name="validator-token"]')?.content ?? "";
}

async function pedir<T>(metodo: string, caminho: string, corpo?: unknown): Promise<T> {
  let r: Response;
  try {
    r = await fetch(caminho, {
      method: metodo,
      headers: metodo === "GET" ? {} : { "Content-Type": "application/json", "X-Validator-Token": token() },
      body: corpo === undefined ? undefined : JSON.stringify(corpo),
    });
  } catch {
    throw new ErroApi("o validator não responde (o processo foi encerrado?)");
  }
  const dados = await r.json().catch(() => ({}));
  if (!r.ok) throw new ErroApi(dados.erro ?? `HTTP ${r.status}`, dados.campo);
  return dados as T;
}

export const api: Api = {
  carregarSessao: () => pedir<SessaoApi>("GET", "/api/sessao"),
  gravar: (id: string, corpo: CorpoResposta) => pedir<{ em: string }>("PUT", `/api/respostas/${encodeURIComponent(id)}`, corpo),
  apagar: async (id: string) => {
    await pedir("DELETE", `/api/respostas/${encodeURIComponent(id)}`);
  },
  enviar: async () => {
    await pedir("POST", "/api/enviar", {});
  },
  gravarGeral: async (texto: string) => {
    await pedir("PUT", "/api/geral", { texto });
  },
};
