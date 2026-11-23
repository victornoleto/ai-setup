# valida — spec

> 2026-11-23. Aprovado por Victor em conversa: formato da pasta, espera do agente, estrutura de componentes.
> Layout aprovado: [`../../DESIGN.md`](../../DESIGN.md) (layout A e quadros `E_*` do mockup;
> referência de código: [`../mockup-A.dc.html`](../mockup-A.dc.html); pedido original: [`../pedido-original.md`](../pedido-original.md)).
> Onde esta spec e o `DESIGN.md` divergirem no visual, vale o `DESIGN.md`; no contrato e no servidor, vale esta spec.

## Objetivo

Uma GUI local para o Victor validar o que agentes fizeram sozinhos. Um agente monta uma **pasta de sessão** (itens,
evidências), roda `valida <pasta>` e fica esperando; o Victor responde item a item, quase só com teclado, e clica
em **Enviar**; o comando imprime as respostas no stdout e sai. Genérica: serve a orq, `card-close`, sessões comuns.

**Sucesso:** um item de validar é lido e respondido em 1–3 min; "Aprovar" é uma tecla; nada se perde se o navegador
fechar; nenhum estado depende de cor; funciona a 390 px sem rolagem horizontal.

**Fora desta entrega:** a skill `valida` para agentes e a sessão do portfolio (os 8 checklists) — passo seguinte.
Sem fila do orq gerada a partir das respostas (pode vir depois, por cima do arquivo).

## Pasta de sessão (contrato v1)

```
<pasta>/
  valida.json      entrada (agente)
  evidencias/      arquivos citados; o servidor só serve daqui
  respostas.json   saída (só o servidor escreve)
```

### `valida.json`

| Campo | Tipo | Regra |
|---|---|---|
| `versao` | `1` | obrigatório |
| `titulo` | string | obrigatório, ≤ 120 |
| `grupos[]` | `{id, nome, contexto?}` | `id` único; `contexto` ≤ 300 |
| `itens[]` | ver abaixo | ≥ 1; `id` único (`[a-z0-9._-]{1,64}`) |

Item comum: `id`, `grupo` (id existente), `tipo` (`validar` \| `decidir`), `titulo` (≤ 160), `contexto` (markdown,
≤ 600), `link?` (só `http://` ou `https://`).

- `validar`: `evidencias?[]`, `agente?: {conferido?: string[], nao_verificado?: string[]}`.
- `decidir`: `opcoes[]` (2–9) `{id, rotulo, detalhe?, recomendada?}`; no máximo uma `recomendada`, e ela vem
  primeiro na tela (a GUI reordena se precisar). `evidencias?` e `agente?` também valem.

Evidência: `legenda?` e um de:

| `tipo` | Campos | Na tela |
|---|---|---|
| `imagem` | `arquivo` (png, jpg, jpeg, webp, gif, svg) | miniatura → lightbox |
| `antes_depois` | `antes`, `depois` (imagens) | lado a lado; lightbox alterna "Lado a lado"/"Deslizante" |
| `log` \| `diff` | `arquivo` (texto ≤ 1 MB) **ou** `texto` (≤ 200 kB) | bloco mono com rolagem própria; diff com linhas `+`/`-` marcadas por sinal e fundo, não só cor |
| `video` | `arquivo` (mp4, webm) | `<video controls>` |

Todo `arquivo` é relativo à pasta e precisa resolver para dentro de `evidencias/` (sem `..`, sem symlink para fora).

Schema publicado em `valida/schema/sessao.v1.json` (JSON Schema 2020-12). O servidor faz a mesma conferência em
Python (`sessao.py`, sem dependência), mais o que o schema não expressa: referências de grupo, ids repetidos,
arquivos existentes, recomendada única, limites de tamanho.

### `respostas.json`

```json
{ "versao": 1, "rodada": 1, "enviado_em": null,
  "respostas": { "<item id>": { "estado": "aprovado", "texto": "", "opcao": null, "em": "2026-11-23T21:04:00-03:00", "rodada": 1 } } }
```

- `estado`: `aprovado` \| `mudanca` (exige `texto`) \| `pulado` \| `decidido` (exige `opcao` ou `texto`; só em `decidir`).
  `aprovado` e `mudanca` só em `validar`. Em `decidir`, "Aceitar a recomendada" grava `decidido` com a `opcao` dela.
- `rodada` em cada resposta é a rodada em que ela foi dada; um `pulado` de rodada anterior volta como pendente
  (recarregar a página na mesma rodada não o traz de volta).
- Item sem chave = faltando. Abrir a sessão de novo soma 1 a `rodada` e zera `enviado_em`; `pulado` continua
  gravado, mas a GUI o trata como pendente (volta na fila, com o aviso "pulado na rodada anterior").
- Respostas de ids que sumiram do `valida.json` são mantidas no arquivo e ignoradas na tela.
- Escrita atômica (arquivo temporário + `os.replace`), uma requisição por resposta.

## CLI

```
valida <pasta> [--port N] [--no-open]   abre e espera
valida check <pasta>                    só confere; imprime os erros, um por linha
```

| Situação | Saída | Código |
|---|---|---|
| `check` ok | nada | 0 |
| Pasta inválida (`check` ou abrir) | erros em stderr (`itens[3].evidencias[0].arquivo: não existe`) | 2 |
| Enviar | `respostas.json` em stdout (uma linha JSON) | 0 |
| `Ctrl-C` / SIGTERM | nada em stdout; respostas já salvas ficam | 130 |
| Porta ocupada com `--port` | mensagem em stderr | 1 |

- Sem `--port`, porta livre escolhida pelo sistema. A URL vai para stderr (`valida: http://127.0.0.1:PORT/`).
- Abre o navegador com `xdg-open` (ou `open` no macOS); `--no-open` pula. O e2e usa `--no-open`.
- Depois do Enviar, o servidor responde à página, imprime, e encerra em ≤ 1 s.
- Um agente roda `valida <pasta>` em background e lê o stdout quando o processo termina.
- `bin/valida` → `python3 valida/cli.py` (stdlib, Python ≥ 3.10).

## Servidor (`server.py`)

Só `127.0.0.1`. `ThreadingHTTPServer`, molde de `orq/src/orq/web/server.py`.

| Rota | O que faz |
|---|---|
| `GET /` | `web/dist/index.html` com o token injetado (`<meta name="valida-token">`) |
| `GET /assets/*` | arquivos de `web/dist/assets` |
| `GET /api/sessao` | `{titulo, pasta, grupos, itens, respostas, rodada}` (itens já validados e normalizados) |
| `GET /evidencias/<caminho>` | arquivo de `<pasta>/evidencias/`, com MIME pela extensão; 404 fora dela |
| `PUT /api/respostas/<id>` | grava uma resposta (corpo `{estado, texto?, opcao?}`), valida contra o item, devolve `{em}` |
| `DELETE /api/respostas/<id>` | desfaz a resposta (volta a faltando) |
| `POST /api/enviar` | grava `enviado_em`, responde `{ok}`, e sinaliza o CLI para imprimir e sair |

Defesas: `Host` precisa ser `127.0.0.1:<porta>` ou `localhost:<porta>`; métodos de escrita exigem `Origin` igual
e o header `X-Valida-Token` (comparação `hmac.compare_digest`); corpo ≤ 64 kB, `texto` ≤ 20.000; CSP
`default-src 'self'; img-src 'self' data:; media-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self';
base-uri 'none'; form-action 'none'; frame-ancestors 'none'`; `X-Content-Type-Options: nosniff`;
`Cache-Control: no-store`. Evidência servida com `Content-Disposition: inline` e, para `svg`, a mesma CSP (sem
script). Erros em JSON `{erro, campo?}` com 400/403/404/405/413.

## Web (`web/`, Svelte 5 + Vite)

Molde de `orq/web`: `package.json` com `dev`, `build` (`vite build && sh stamp.sh > dist/src.hash`), `check`
(svelte-check), `test` (vitest), `e2e` (Playwright). `dist/` versionado; `doctor.sh` compara o hash e acusa dist
velho. Fontes IBM Plex por `@fontsource` (nada de Google Fonts). Markdown: `marked` + `DOMPurify`.
Links do contexto e "Abrir ao vivo" abrem em nova aba com `rel="noopener noreferrer"`.

```
src/
  App.svelte            carrega a sessão; layout largo ou estreito (matchMedia ≤ 720px); roteia o teclado
  app.css               tokens do DESIGN.md (claro e escuro), base
  lib/estado.svelte.ts  runes: sessao, respostas, atualId, salvoEm, enviado; derivados: progresso, pendentes,
                        proximoPendente(); ações: responder, desfazer, ir, enviar (chamam api.ts)
  lib/teclado.ts        (evento, contexto) → ação | null — função pura
  lib/api.ts            fetch com token; erros viram mensagem na TopBar ("Não salvou: …", com tentar de novo)
  lib/md.ts · tema.ts (toggle, preferência em localStorage com try/catch) · fmt.ts (hora "hh:mm")
  components/
    TopBar  Selo  Icon
    Lista/      Progresso  GrupoFaixa  LinhaItem
    Item/       ItemView  ContextoGrupo  CartaoDecidir  Evidencias  Miniatura  AntesDepois  BlocoTexto
                Agente  BarraNavegacao
    Resposta/   PainelResposta (lateral ou faixa)  RespostaValidar  RespostaDecidir  NestaSessao
    Lightbox  Resumo  Enviado
```

Comportamento (detalhe visual no `DESIGN.md`):
- Ao abrir: vai ao primeiro pendente (faltando ou pulado); sem pendentes, ao resumo.
- Responder salva na hora (PUT), atualiza "Salvo às hh:mm" e vai ao próximo pendente; sem pendentes, abre o
  resumo. Falha de rede: a resposta fica marcada "não salvo" e a tela não avança.
- Rascunho do campo "O que quero que mude" por item fica em memória ao navegar (não vai ao disco até
  "Pedir mudança").
- Itens já respondidos podem ser abertos e respondidos de novo (sobrescreve).
- Enviar com pendentes é permitido; o resumo avisa "X itens ainda esperam você; voltam na próxima sessão".

### Teclado

Ativo quando o foco está na página e fora de campo de texto (rodapé diz "Teclado ativo"/"Teclado pausado").

| Tecla | Ação |
|---|---|
| `A` | validar: aprovar · decidir: confirmar escolha/texto, ou aceitar a recomendada |
| `M` | focar o campo de mudança/comentário |
| `P` | pular |
| `J` / `→` | próximo · `K` / `←` anterior (no lightbox, `←`/`→` trocam a evidência) |
| `1`–`9` | escolher opção (decidir) |
| `E` | abrir a primeira evidência no lightbox |
| `R` | resumo |
| `Esc` | fecha lightbox → sai do campo → volta do resumo |
| `Ctrl+Enter` | no campo: pedir mudança (validar) / confirmar (decidir) · no resumo: enviar |

Atalhos com `Ctrl`/`Alt`/`Meta` (exceto `Ctrl+Enter`) passam direto para o navegador.

## Acessibilidade

Selo = ícone + palavra + claridade (tabela de estados do `DESIGN.md`); nunca só cor; nada de vermelho × verde.
Lista é `nav` com `aria-current` no item atual; lightbox é `dialog` modal com foco preso e retorno de foco;
botões com o atalho no nome acessível (`Aprovar (A)`); `prefers-reduced-motion` respeitado.

## Testes

- **Python (`unittest`, `valida/tests/`)**: `sessao.py` — cada regra do contrato com um caso que falha e um que
  passa; path traversal (`../`, absoluto, symlink para fora); `respostas.json` (escrita atômica, rodada, pulado
  pendente, estado incompatível com o tipo → 400). `server.py` — Host errado 403, sem token 403, Origin errado 403,
  corpo grande 413, evidência fora da pasta 404, `POST /api/enviar` encerra e o CLI imprime o JSON (processo real
  com `--no-open`).
- **Vitest**: `teclado.ts` (tabela inteira, campo de texto ignora, modificadores), `estado.svelte.ts`
  (próximo pendente, progresso, pulado da rodada anterior).
- **Playwright e2e (`web/e2e/`)**: sobe `valida fixtures/sessao-exemplo --no-open --port <livre>` numa cópia
  temporária da fixture. Fluxos: `A` aprova e avança; `M` + texto + `Ctrl+Enter` pede mudança; `P` pula; `J`/`K`;
  `1`–`3` e `A` em decidir; `A` sem escolha aceita a recomendada; `E` abre lightbox, `→` troca, `Esc` fecha e o foco
  volta; tecla dentro do campo não dispara atalho; recarregar mantém respostas; `R` e `Ctrl+Enter` enviam → o
  processo sai com 0 e o stdout é o JSON esperado. A 390×844: sem rolagem horizontal
  (`scrollWidth ≤ clientWidth`), lista abre por cima pelo botão "Item N de M", faixa de resposta embaixo aprova e
  pede mudança, lightbox funciona. Tema escuro: um caso que troca e confere `data-theme`.
- Fixture `fixtures/sessao-exemplo/`: 3 grupos, 9 itens (7 validar com imagem, antes × depois, log, diff, um sem
  evidência; 2 decidir), imagens SVG neutras.

## Integração no ai-setup

`bin/valida`; `docs/valida.md` (uso, contrato resumido, segurança) e linha na tabela do `README.md`;
`doctor.sh` confere `python3 ≥ 3.10`, `valida/web/dist/index.html` e o hash do dist; `tests/` roda os unittest do
valida junto. Commits com caminhos explícitos, autor `Victor Noleto <victornoleto95@gmail.com>`.
