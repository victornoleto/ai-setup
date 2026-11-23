// Espelho do contrato v1 (docs/specs/2026-11-23-valida-design.md). O servidor já validou e normalizou.

export type Grupo = { id: string; nome: string; contexto?: string };

export type Evidencia =
  | { tipo: "imagem" | "video"; arquivo: string; legenda?: string }
  | { tipo: "antes_depois"; antes: string; depois: string; legenda?: string }
  | { tipo: "log" | "diff"; arquivo?: string; texto?: string; legenda?: string };

export type Opcao = { id: string; rotulo: string; detalhe?: string; recomendada?: boolean };

type ItemBase = {
  id: string;
  grupo: string;
  titulo: string;
  contexto: string;
  link?: string;
  evidencias?: Evidencia[];
  agente?: { conferido?: string[]; nao_verificado?: string[] };
};
export type ItemValidar = ItemBase & { tipo: "validar" };
export type ItemDecidir = ItemBase & { tipo: "decidir"; opcoes: Opcao[] };
export type Item = ItemValidar | ItemDecidir;

export type EstadoResposta = "aprovado" | "mudanca" | "pulado" | "decidido";
export type Resposta = { estado: EstadoResposta; texto?: string; opcao?: string | null; em: string; rodada?: number };
export type CorpoResposta = { estado: EstadoResposta; texto?: string; opcao?: string | null };

export type SessaoApi = {
  titulo: string;
  pasta: string;
  grupos: Grupo[];
  itens: Item[];
  respostas: Record<string, Resposta>;
  rodada: number;
};

export interface Api {
  carregarSessao(): Promise<SessaoApi>;
  gravar(id: string, corpo: CorpoResposta): Promise<{ em: string }>;
  apagar(id: string): Promise<void>;
  enviar(): Promise<void>;
}
