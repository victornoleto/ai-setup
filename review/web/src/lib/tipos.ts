// Espelho do contrato da spec 2026-12-03: o review.md já lido pelo servidor (documento.py) e as respostas na
// versão 3 (sessao.py). O servidor já validou e normalizou.

// Diff parseado pelo servidor (sessao.parse_diff). Vazio quando o texto não é diff unificado.
export type LinhaDiff = { tipo: " " | "+" | "-"; antigo: number | null; novo: number | null; texto: string };
export type Hunk = { cabecalho: string; linhas: LinhaDiff[] };
export type ArquivoDiff = { arquivo: string; hunks: Hunk[] };

export type Opcao = { id: string; rotulo: string; detalhe?: string; recomendada?: boolean };
export type BlocoDecidir = { tipo: "decidir"; id: string; pergunta: string; contexto: string; opcoes: Opcao[] };

// O índice do bloco na seção é o que a anotação cita. `arquivo`, `antes` e `depois` começam por "evidencias/".
export type Bloco =
  | { tipo: "md"; texto: string }
  | { tipo: "imagem"; arquivo: string; legenda: string }
  | { tipo: "antes_depois"; antes: string; depois: string; legenda?: string }
  | { tipo: "log"; arquivo: string; legenda?: string }
  | { tipo: "video"; arquivo: string; legenda?: string }
  | { tipo: "diff"; texto?: string; arquivo?: string; legenda?: string; arquivos_diff: ArquivoDiff[] }
  | BlocoDecidir;

// `mudou` e `nova` comparam o texto com o do último envio, aprovada ou não: o selo sai de regras.estadoSelo.
export type Secao = {
  id: string;
  titulo: string;
  hash: string;
  estado: "aprovada" | "pendente";
  mudou: boolean;
  nova: boolean;
  subtitulos: { id: string; titulo: string }[];
  blocos: Bloco[];
};

export type TipoAnotacao = "comentario" | "pergunta" | "riscar" | "joinha";
export type Mensagem = {
  de: "dono" | "agente";
  texto: string;
  rodada: number;
  em: string;
  estado?: "feito" | "respondido" | "pendente";
  commit?: string;
};
export type Linhas = { arquivo: string; lado: "novo" | "antigo"; de: number; ate: number };
export type Regiao = { x: number; y: number; w: number; h: number };

// Aponta para um trecho (trecho + ancora), linhas ou região de um bloco; para a seção inteira (bloco e arquivo
// nulos); ou para um arquivo do modal. `secao` "inicio" é a abertura, antes da primeira seção.
export type Anotacao = {
  id: string;
  tipo: TipoAnotacao;
  secao: string;
  bloco: number | null;
  arquivo: string | null;
  trecho?: string;
  ancora?: { de: number; ate: number };
  linhas?: Linhas;
  regiao?: Regiao;
  conversa: Mensagem[];
};
// O que a página manda: o alvo só vale na criação; depois, o servidor só lê `tipo` e `texto`.
export type CorpoAnotacao = Omit<Anotacao, "id" | "conversa"> & { texto?: string };
export type RespostaAnotacao = { tipo: TipoAnotacao; texto: string };

export type Decisao = { opcao: string | null; texto: string; em: string; rodada: number };
export type Veredito = "aprovada" | "mudancas" | "pendente";
export type Cabecalho = { repositorio: string | null; alvo: string | null; patch: string | null; veredito: string | null };
export type ArquivoPatch = { caminho: string; adicoes: number; remocoes: number };

export type SessaoApi = {
  titulo: string;
  pasta: string;
  cabecalho: Cabecalho;
  abertura: Bloco[];
  secoes: Secao[];
  arquivos: ArquivoPatch[];
  anotacoes: Anotacao[];
  decisoes: Record<string, Decisao>;
  comentario_geral: string;
  rodada: number;
};

export interface Api {
  carregarSessao(): Promise<SessaoApi>;
  aprovarSecao(id: string): Promise<{ em: string }>;
  desaprovarSecao(id: string): Promise<void>;
  gravarAnotacao(id: string, corpo: CorpoAnotacao | RespostaAnotacao): Promise<Anotacao>;
  removerAnotacao(id: string): Promise<void>;
  decidir(id: string, corpo: { opcao?: string; texto?: string }): Promise<{ em: string }>;
  desfazerDecisao(id: string): Promise<void>;
  gravarGeral(texto: string): Promise<void>;
  enviar(): Promise<{ veredito: Veredito }>;
  arquivo(caminho: string): Promise<{ caminho: string; hunks: Hunk[] }>;
  /** `pasta` identifica a página: o servidor só conta como "página esperando" a da pasta dele. */
  pulso(pasta: string): Promise<{ rodada: number; pasta: string }>;
}
