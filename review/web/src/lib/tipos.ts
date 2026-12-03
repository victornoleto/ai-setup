// Espelho do contrato v2 (docs/specs/2026-11-23-valida-design.md). O servidor já validou e normalizou.

export type Grupo = { id: string; nome: string; contexto?: string };

export type Evidencia =
  | { tipo: "imagem" | "video"; arquivo: string; legenda?: string }
  | { tipo: "antes_depois"; antes: string; depois: string; legenda?: string }
  | { tipo: "log"; arquivo?: string; texto?: string; legenda?: string }
  | { tipo: "diff"; arquivo?: string; texto?: string; legenda?: string; arquivos_diff?: ArquivoDiff[] };

// Diff parseado pelo servidor (sessao.parse_diff). Vazio quando o texto não é diff unificado.
export type LinhaDiff = { tipo: " " | "+" | "-"; antigo: number | null; novo: number | null; texto: string };
export type ArquivoDiff = { arquivo: string; hunks: { cabecalho: string; linhas: LinhaDiff[] }[] };

// alvo: "contexto" | "agente" | "evidencia:N". Âncora de texto: deslocamento em caracteres no textContent do alvo.
export type Anotacao = {
  id: string;
  alvo: string;
  tipo: "comentario" | "riscar";
  trecho?: string;
  texto?: string;
  linhas?: { arquivo: string; lado: "novo" | "antigo"; de: number; ate: number };
  regiao?: { x: number; y: number; w: number; h: number };
  ancora?: { de: number; ate: number };
};

export type Opcao = { id: string; rotulo: string; detalhe?: string; recomendada?: boolean };

type ItemBase = {
  id: string;
  grupo: string;
  titulo: string;
  contexto: string;
  link?: string;
  evidencias?: Evidencia[];
  agente?: { conferido?: string[]; nao_verificado?: string[] };
  arquivos?: string[];
};
export type ItemValidar = ItemBase & { tipo: "validar" };
export type ItemDecidir = ItemBase & { tipo: "decidir"; opcoes: Opcao[] };
export type Item = ItemValidar | ItemDecidir;

export type EstadoResposta = "aprovado" | "mudanca" | "pulado" | "decidido";
export type Resposta = {
  estado: EstadoResposta; texto?: string; opcao?: string | null; em: string; rodada?: number; anotacoes?: Anotacao[];
};
export type CorpoResposta = { estado: EstadoResposta; texto?: string; opcao?: string | null; anotacoes?: Anotacao[] };

export type SessaoApi = {
  titulo: string;
  pasta: string;
  grupos: Grupo[];
  itens: Item[];
  respostas: Record<string, Resposta>;
  rodada: number;
  comentario_geral?: string;
};

export interface Api {
  carregarSessao(): Promise<SessaoApi>;
  gravar(id: string, corpo: CorpoResposta): Promise<{ em: string }>;
  apagar(id: string): Promise<void>;
  enviar(): Promise<void>;
  gravarGeral(texto: string): Promise<void>;
}
