# review — spec

> 2026-12-03. Desenho aprovado por Victor no modo de plano (três colunas, `review.md` em disco, modal do arquivo,
> conversa por rodada). Substitui o contrato de [`2026-11-23-valida-design.md`](2026-11-23-valida-design.md): a tela
> de itens sai, e a página de leitura entra. O visual segue o [`../../DESIGN.md`](../../DESIGN.md) (tokens, selos,
> anotação); onde esta spec e ele divergirem no layout, vale esta spec, e o `DESIGN.md` é atualizado na implementação.

## Objetivo

Uma página local em que o Victor lê a revisão de uma entrega como **leitura obrigatória**, anota no ponto exato,
aprova seção a seção e devolve tudo ao agente. O agente escreve uma **pasta de sessão** (um markdown e as
evidências), roda `review <pasta>` e espera. O comando imprime as respostas em JSON no stdout e sai.

**Sucesso:** o texto é a coluna larga; texto, diff e evidência estão na mesma tela; o agente só escreve arquivos
(nenhum patch em chamada de ferramenta); nada se perde se o navegador fechar; nenhum estado depende de cor;
funciona a 390 px sem rolagem horizontal.

**Origem:** o piloto do plannotator em 10 PRs de um projeto (2026-12-03) aprovou o conteúdo da revisão e reprovou a
forma: texto em coluna estreita, guia a dois cliques do diff, patch inteiro na chamada da ferramenta.

## Pasta de sessão

```
<pasta>/
  review.md        entrada (o agente escreve)
  evidencias/      arquivos citados e o patch do alvo; o servidor só serve daqui
  replicas.json    entrada da rodada 2 em diante (o agente escreve): a resposta a cada anotação
  respostas.json   saída (só o review escreve)
  .porta           a porta usada, para a rodada seguinte abrir na mesma
```

Fica fora do controle de versão: o scratchpad da sessão, ou uma pasta que o git do projeto já ignora.

## `review.md`

Até 1 MB. Três partes, nesta ordem: front matter (opcional), o título (`#`, exatamente um) e as seções (`##`, ao
menos uma). Só cabeçalho ATX (`#`); cabeçalho dentro de bloco de código não conta.

### Front matter

Entre duas linhas `---`, no topo, em `chave: valor`, uma por linha. Chave desconhecida é erro.

| Chave | Regra | Para quê |
|---|---|---|
| `repositorio` | caminho absoluto de uma pasta que existe | botão "Abrir no editor" do modal |
| `alvo` | texto, ≤ 120 | rótulo no topo (`develop..feat/login`) |
| `patch` | arquivo em `evidencias/`, diff unificado, ≤ 5 MB | alimenta o modal do arquivo |
| `veredito` | texto, ≤ 160 | o veredito do agente, mostrado sob o título (o do dono é o de `respostas.json`) |

O título da página é o `#`: não há `titulo` no front matter.

### Seções

- `##` abre uma **seção**, a unidade de aprovação. `###` a `######` são subtítulos; só o `###` entra no sumário.
- O texto entre o `#` e o primeiro `##` é a **abertura**: aparece no topo, aceita anotação (seção `inicio`) e não
  se aprova.
- **Id** da seção: o título em minúsculas, sem acento, com o que não é letra ou número trocado por `-`, até 64
  caracteres; repetido ganha `-2`, `-3`. Numa revisão de branch o título começa pelo hash curto do commit, o que
  mantém o id entre rodadas.
- **Hash** da seção: sha256 do markdown dela mais o sha256 de cada arquivo de evidência que ela cita. É ele que
  diz se a seção mudou entre rodadas.

### Blocos

O servidor divide o corpo de cada seção numa lista ordenada de blocos; o índice do bloco é o que a anotação cita.

| Bloco | Como se escreve | Na tela |
|---|---|---|
| `md` | markdown comum (GFM), inclusive bloco de código | texto anotável |
| `imagem` | `![legenda](evidencias/x.png)` sozinha na linha (png, jpg, jpeg, webp, gif, svg) | miniatura → galeria, com região anotável |
| `diff` | bloco de código ` ```diff `, ou `:::diff` com `arquivo:` | diff anotável por linha |
| `log` | `:::log` com `arquivo:` (texto ≤ 1 MB) | bloco mono com rolagem própria, anotável |
| `antes-depois` | `:::antes-depois` com `antes:` e `depois:` | lado a lado; na galeria, "Lado a lado" e "Deslizante" |
| `video` | `:::video` com `arquivo:` (mp4, webm) | `<video controls>` |
| `decidir` | `:::decidir` (abaixo) | cartão de pergunta com opções |

Um bloco `:::nome` vai até a linha `:::`. Nos blocos de evidência o corpo é `chave: valor`, e toda evidência aceita
`legenda:` (≤ 120). Todo arquivo resolve para dentro de `evidencias/` (sem `..`, sem symlink para fora) e precisa
existir. Imagem no meio de um parágrafo é erro.

```markdown
:::decidir
Mensagem de erro quando o e-mail não existe?

Hoje a tela diz "e-mail não cadastrado".

- [ ] genérica — não revela se a conta existe
- [ ] específica
Recomendada: genérica
:::
```

`decidir`: a primeira linha é a pergunta (≤ 160); as linhas até a primeira opção são o contexto (≤ 600); 2 a 9
opções `- [ ] rótulo`, com ` — detalhe` opcional; `Recomendada:` repete um rótulo, no máximo uma. O id da decisão
é o slug da pergunta, e o da opção, o slug do rótulo. A recomendada aparece primeiro.

### Links

- `http(s)://…` abre em outra aba.
- `#id-da-secao` rola até a seção.
- Qualquer outro destino é **link de código**, no formato `caminho`, `caminho:linha` ou `caminho:de-ate`, relativo
  ao repositório, sem `..` e sem `/` no começo: `[auth/login.py:42](auth/login.py:42)`. Abre o modal do arquivo.
  Destino fora desse formato é erro.

## `respostas.json` (versão 3)

```json
{ "versao": 3, "rodada": 2, "enviado_em": null, "veredito": null, "comentario_geral": "",
  "secoes":   { "a1b2c3-normaliza-o-e-mail": { "estado": "aprovada", "hash": "…", "em": "…", "rodada": 1 } },
  "lido":     { "a1b2c3-normaliza-o-e-mail": "…hash no último envio…" },
  "decisoes": { "mensagem-de-erro-quando-o-e-mail-nao-existe": { "opcao": "generica", "texto": "", "em": "…", "rodada": 1 } },
  "anotacoes": [ {
      "id": "a…", "tipo": "comentario", "secao": "a1b2c3-normaliza-o-e-mail", "bloco": 0, "arquivo": null,
      "trecho": "antes da consulta", "ancora": { "de": 120, "ate": 137 },
      "conversa": [ { "de": "dono", "texto": "E o e-mail com espaço no fim?", "rodada": 1, "em": "…" },
                    { "de": "agente", "estado": "feito", "texto": "Passou a aparar.", "commit": "9f8e7d6", "rodada": 2, "em": "…" } ] } ] }
```

- **Seção:** só a aprovada tem chave. Ao abrir, aprovação cujo `hash` difere do atual é descartada.
- **`lido`:** foto dos hashes de todas as seções a cada envio. Seção não aprovada cujo hash difere do `lido` é
  "mudou desde a sua leitura"; seção sem entrada em `lido`, da rodada 2 em diante, é "nova".
- **Anotação**, quatro tipos:

  | `tipo` | Significa | Texto | É pedido |
  |---|---|---|---|
  | `comentario` | pedido de ajuste | obrigatório | sim |
  | `pergunta` | dúvida; o código fica como está | obrigatório | sim |
  | `riscar` | tirar o trecho (só com `trecho`) | opcional | sim |
  | `joinha` | isto está bom | opcional | não |

- **Onde a anotação aponta**, um destes:
  - no documento: `secao` e `bloco`, mais `trecho` e `ancora` (deslocamento em caracteres no texto do bloco),
    ou `linhas` (`arquivo`, `lado`, `de`, `ate`) num bloco de diff, ou `regiao` (`x`, `y`, `w`, `h` em fração)
    numa imagem;
  - na seção inteira: só `secao` (comentário ou pergunta);
  - no modal: `arquivo`, com `linhas` ou sem (comentário sobre o arquivo), e `secao` de onde o modal foi aberto.
- **Conversa:** a página manda só o texto do dono; o servidor monta a lista. Texto novo do dono substitui a
  mensagem dele da rodada atual, ou entra como mensagem nova se a última é do agente. A página nunca altera
  mensagem do agente.
- **Pedido aberto:** anotação que é pedido e cuja última mensagem não é do agente.
- **`veredito`**, calculado no envio: `aprovada` (toda seção aprovada, nenhum pedido aberto, toda decisão
  respondida), `mudancas` (há pedido aberto), `pendente` (o resto).
- **Rodada:** a primeira abertura é a 1. Abrir de novo soma 1 só se a rodada anterior foi enviada, e zera
  `enviado_em` e `veredito`.
- Âncora de texto que não bate mais procura o `trecho` na seção; se não acha, a anotação fica **solta**: aparece
  no painel com o trecho citado e o aviso "o trecho não está mais no texto".
- Limites: texto ≤ 20.000, trecho ≤ 4.000, 500 anotações. Escrita atômica, uma requisição por mudança.

## `replicas.json`

```json
{ "rodada": 1,
  "replicas": { "a…": { "estado": "feito", "texto": "Passou a aparar.", "commit": "9f8e7d6" } } }
```

`rodada` é a rodada do envio a que o arquivo responde (o `rodada` do JSON recebido), isto é, a rodada que abre
menos 1. `estado`: `feito`,
`respondido` ou `pendente`; `texto` obrigatório; `commit` opcional (7 a 40 hexadecimais). Ao abrir, o servidor
junta cada réplica à conversa da anotação: substitui a mensagem do agente da rodada que abre, ou acrescenta.
Arquivo de outra rodada, id que não existe ou estado fora da lista: erro no `check` e ao abrir.

## CLI

```
review <pasta> [--port N] [--no-open]   abre e espera
review check <pasta>                    só confere; um erro por linha (`secoes[2].blocos[1].arquivo: não existe`)
```

Códigos de saída iguais aos de hoje: 0 (enviado, ou `check` sem erro), 1 (porta de `--port` ocupada), 2 (pasta
inválida), 130 (`Ctrl-C`/SIGTERM, sem stdout). No envio, o stdout é `respostas.json` em uma linha.

- **Porta:** `--port`; senão a de `.porta`, se estiver livre; senão uma livre. A usada é gravada em `.porta`.
- **Navegador:** depois de subir, o comando espera até 3 s por um pedido a `/api/pulso`. Se chega, há uma página
  esperando a versão nova e o navegador não é aberto de novo; senão abre (`xdg-open`/`open`), salvo `--no-open`.

## Servidor

Defesas iguais às de hoje: só `127.0.0.1`; `Host` local; escrita exige `Origin` local e o header `X-Review-Token`;
corpo ≤ 512 kB; CSP sem rede externa; `nosniff`; `no-store`; erros em JSON `{erro, campo?}`.

| Rota | O que faz |
|---|---|
| `GET /` | `index.html` com o token (`<meta name="review-token">`) |
| `GET /api/sessao` | `{titulo, pasta, cabecalho, abertura, secoes, arquivos, anotacoes, decisoes, comentario_geral, rodada}` |
| `GET /api/arquivo?caminho=` | `{caminho, hunks}` do patch; 404 se o arquivo não está nele |
| `GET /api/pulso` | `{rodada, pasta}` |
| `GET /evidencias/<caminho>` | arquivo de `evidencias/`; 404 fora dela |
| `PUT` · `DELETE /api/secoes/<id>` | aprova a seção · desfaz |
| `PUT` · `DELETE /api/anotacoes/<id>` | cria ou atualiza (tipo, onde aponta, texto do dono) · remove |
| `PUT` · `DELETE /api/decisoes/<id>` | `{opcao?, texto?}` (um dos dois) · desfaz |
| `PUT /api/geral` | `{texto}` |
| `POST /api/enviar` | grava `enviado_em`, `lido` e `veredito`, responde `{ok, veredito}` e encerra |

Em `/api/sessao`, cada seção vem como `{id, titulo, hash, estado, mudou, nova, subtitulos, blocos}`, e `arquivos`
lista os arquivos do patch com adições e remoções. O diff de um arquivo só é enviado quando o modal o pede.

Módulos: `documento.py` (novo: front matter, seções, blocos, links, conferência) e `sessao.py` (fica com
`caminho_evidencia`, `parse_diff`, limites e a classe `Respostas`, reescrita para a versão 3).

## Página

```
┌─────────────────────────────────────────────────────────────────────────────────────────────┐
│ review · app · develop..feat/x     3 de 7 seções aprovadas · Salvo 14:02      Tema  [Enviar] │
├──────────────┬──────────────────────────────────────────────────────────┬──────────────────┤
│ SUMÁRIO      │ LEITURA (cartão até 1040 px)                              │ ANOTAÇÕES        │
│ 248 px       │ # Título · veredito do agente                             │ 320 px           │
│ ✓ Resumo     │ ## a1b2c3 Corrige o login            [Aprovar seção  A]   │ Nesta seção (2)  │
│ ▸ a1b2c3 …   │ texto · link de código · evidência · decisão              │ cartões          │
│ ○ d4e5f6 … 2 │ ## d4e5f6 …                                               │ Outras seções    │
│ legenda      │                                                           │ Comentário geral │
└──────────────┴──────────────────────────────────────────────────────────┴──────────────────┘
```

A página não rola: cada coluna rola por dentro.

- **Topo (48 px):** "review", a pasta do repositório e o alvo em texto quieto; progresso ("3 de 7 seções
  aprovadas"); "Salvo às hh:mm"; tema; botão primário. O primário diz **Aprovar entrega** quando não há pedido
  aberto nem decisão sem resposta, e **Enviar anotações** quando há. Os dois abrem o Resumo.
- **Sumário:** lista de seções com o selo de estado e a contagem de anotações; `###` recuado, só para navegar. A
  seção em leitura (o último `##` acima de uma linha a 96 px do topo da coluna) fica marcada, com `aria-current`.

  | Estado | Selo (ícone + palavra) |
  |---|---|
  | pendente | relógio, "Espera você" |
  | aprovada | check, "Aprovada" |
  | mudou desde a sua leitura | lápis, "Mudou" |
  | nova | mais, "Nova" |

- **Leitura:** um documento contínuo. Parágrafo com largura de leitura (~80 caracteres); diff, tabela e evidência
  na largura do cartão. O cabeçalho de cada seção tem **Aprovar seção `A`** (vira "Aprovada · desfazer") e
  **Comentar a seção**.
- **Seleção** num bloco de texto: barra flutuante com **Comentar `C`**, **Perguntar `Q`**, **Riscar `D`**,
  **Joinha `L`** e os rótulos rápidos de hoje. Comentar e Perguntar abrem o popover (trecho citado, campo de 3
  linhas, `Ctrl+Enter`). Riscar e Joinha gravam na hora. Diff: clique no número da linha e `Shift`+clique.
  Imagem: `G` na galeria e arrastar.
- **Destaque** pela CSS Custom Highlight API: comentário e pergunta, sublinhado + fundo (a pergunta com
  sublinhado pontilhado); riscar, tachado; joinha, fundo claro + ícone na margem.
- **Anotações (direita):** cartões da seção em leitura, depois os das outras, agrupados por seção. Cartão:
  número, ícone e palavra do tipo, onde aponta, trecho (3 linhas no máximo), a conversa, campo "Responder"
  quando a última mensagem é do agente, Editar e Remover. A mensagem do agente traz o estado em palavra (Feito,
  Respondido, Pendente) e o commit. Clicar no cartão rola até o trecho. No fim, o comentário geral.
- **Modal do arquivo:** `<dialog>` não modal num palco que cobre sumário e leitura e deixa as anotações à vista e
  editáveis (o palco da galeria de hoje). Cabeçalho: caminho, `+A −R`, anterior e próximo arquivo do patch,
  **Abrir no editor** (`vscode://file/<repositorio>/<caminho>:<linha>`; só com `repositorio`). Corpo: o diff do
  arquivo, rolado até a linha do link, com anotação por linha, e a caixa "Comentário sobre este arquivo".
  Arquivo fora do patch: "Sem alteração neste alvo" e o botão do editor. `Esc` fecha.
- **Decisão:** o cartão `CartaoDecidir` de hoje, dentro do texto; escolher grava na hora.
- **Resumo:** contagens (seções aprovadas e faltando, pedidos abertos por tipo, joinhas, decisões), a frase "Vai
  como: aprovada / com mudanças pedidas / pendente", a lista dos pedidos, o comentário geral. Com seções faltando
  e sem pedido aberto, o botão **Aprovar as N seções que faltam**. **Enviar `Ctrl+Enter`** e "Voltar `Esc`".
- **Enviado:** "Enviado. Esperando a versão nova." A página consulta `/api/pulso` a cada 1,5 s; quando a rodada
  muda e a `pasta` é a mesma, recarrega. Embaixo: "Se a página não voltar, o comando abre outra aba."
- **Tela estreita (≤ 720 px):** o sumário vira o botão "Seção 3 de 7", que abre por cima; as anotações viram a
  faixa de baixo ("N anotações · Ver"); barra e popover ficam presos embaixo.

### Teclado

Ativo com o foco na página e fora de campo de texto; o rodapé diz "Teclado ativo" ou "Teclado pausado".

| Tecla | Ação |
|---|---|
| `J` / `K` | seção seguinte / anterior |
| `A` | aprova a seção em leitura e vai à próxima não aprovada; sem nenhuma, abre o Resumo |
| `C` `Q` `D` `L` | comentar, perguntar, riscar, joinha (com seleção) |
| `E` · `G` | abrir a primeira evidência da seção · marcar região (galeria) |
| `←` / `→` | na galeria, troca a evidência; no modal, troca o arquivo |
| `R` | Resumo |
| `Esc` | descarta a seleção → fecha modal ou galeria → sai do campo → volta do Resumo |
| `Ctrl+Enter` | no popover ou no campo: grava · no Resumo: envia |

### Acessibilidade

Selo = ícone + palavra + claridade, nunca só cor, nada de vermelho contra verde. Sumário é `nav`; modal e galeria
devolvem o foco ao fechar; botões levam o atalho no nome acessível; `prefers-reduced-motion` respeitado; contraste
AA nos dois temas.

### Componentes

```
src/
  App.svelte               carrega, escolhe largo ou estreito, roteia o teclado
  lib/  estado.svelte.ts (reescrito: seções, anotações, decisões, pedidos abertos, veredito)
        teclado.ts (tabela nova) · acoes.ts · api.ts · ancora.ts · anotador.svelte.ts · md.ts · galeria.ts · tema.ts · fmt.ts
  components/
    TopBar  Selo  Icon  Resumo  Enviado  SlideEvidencia
    Sumario/     Sumario  LinhaSecao  Progresso
    Documento/   Documento  Secao  Bloco  Evidencia  Miniatura  AntesDepois  Diff  BlocoTexto  CartaoDecidir
    Painel/      Painel  Cartao  Conversa  ComentarioGeral
    Anotacao/    Anotador  Regioes
    ModalArquivo
```

Saem: `Lista/*`, `ItemView`, `ContextoGrupo`, `Agente`, `BarraNavegacao`, `PainelResposta`, `RespostaValidar`,
`RespostaDecidir`, `NestaSessao`. `md.ts` passa a transformar o link de código num botão em vez de tirar o `href`.

## Testes

- **Python (`unittest`):**
  - `documento.py`: cada regra com um caso que passa e um que falha (front matter, um só `#`, ids repetidos,
    cabeçalho dentro de bloco de código, cada bloco `:::`, imagem no meio do parágrafo, link de código, limites,
    traversal); o hash muda quando um arquivo de evidência muda.
  - respostas: aprovação descartada quando o hash muda; `mudou` e `nova`; regra da conversa; réplicas (junta,
    substitui, recusa rodada errada e id inexistente); `veredito` nos três casos; a rodada só soma depois de envio.
  - servidor: as defesas de hoje e as rotas novas. CLI: códigos de saída, reuso de `.porta`, não abrir o
    navegador quando chega um `/api/pulso`.
- **Vitest:** `teclado.ts` (tabela inteira), `estado.svelte.ts` (progresso, próxima não aprovada, pedido aberto,
  veredito), `ancora.ts` (a busca pelo trecho quando o texto mudou).
- **Playwright (1440 e 390):** comentar uma palavra, perguntar, riscar uma frase, joinha; aprovar seção com `A`;
  comentar a seção; o sumário acompanha a rolagem; abrir o modal por link de código e anotar uma linha; região na
  imagem; decidir; Resumo e envio (o processo sai com 0 e o JSON esperado); rodada 2 (a página esperando recarrega
  sozinha, mostra a réplica, a seção alterada volta a "Mudou" e a igual segue aprovada); sem rolagem horizontal
  a 390 px; tema escuro.
- **Fixture** `fixtures/sessao-exemplo/`: `review.md` com todos os blocos, um patch de 3 arquivos, imagens SVG
  neutras, e `rodada-2/` com o `review.md` alterado e o `replicas.json`.

## Troca de nome

Antes de qualquer mudança de comportamento, num commit só, com as suítes de hoje passando:

- `validator/` → `review/`; `bin/validator` → `bin/review`; `skills/validator/` → `skills/review/`;
  `docs/validator.md` → `docs/review.md`. O arquivo de sessão `validator.json` vira `review.json` neste commit e
  some quando o contrato em markdown entra.
- Citações: `adapters/MANIFEST`, `doctor.sh` (bloco do `dist`), `README.md`, `docs/catalogo.md`,
  `docs/plannotator.md`.
- Por dentro: `X-Review-Token`, `<meta name="review-token">`, `<title>`, marca no topo, chave `review:tema`,
  `REVIEW_DEV_PORT`, pacote `review-web`, classe `ReviewServer`, mensagens `review: …`, fixtures do e2e.

## Skills e docs

- **`skills/revisao`**: passos 1 a 5 como hoje. O passo 6 escreve o `review.md` e o patch
  (`git diff <de> <até> > evidencias/alvo.diff`), roda `review check` e abre `review <pasta>` em background. O
  passo 7 aplica um commit por pedido, escreve `replicas.json`, reescreve o `review.md` e reabre. O passo 8
  registra no ai-memory quando o veredito é `aprovada`. Regras do texto: o problema e como foi resolvido primeiro
  (seção "Resumo"); uma seção por commit numa branch, por importância num commit só; só as principais alterações,
  cada uma com link de código, e trecho de diff só quando explica o que o texto não explica; os rótulos do piloto
  (O que mudou, Por quê, O que resolve, Conferir, Provado, Não verificado).
- **`skills/review`**: curta, para qualquer leitura que peça o julgamento do dono; aponta para `docs/review.md`,
  a única fonte do formato.
- **`docs/review.md`**: uso, formato, teclado, segurança, desenvolvimento. **`docs/plannotator.md`**: fim do
  piloto e a decisão; o plannotator segue na revisão do plano. `README.md` e `docs/catalogo.md` acompanham.
- **`review/LICENSE.plannotator`**: os valores dos tokens de tema vieram de `packages/ui` do plannotator
  (Apache-2.0, © backnotprop), em 2026-11-27. O arquivo leva a atribuição e o texto da licença. Nenhum código do
  plannotator é copiado.

## Fora desta entrega

Histórico das entregas por projeto; resposta ao vivo por outra sessão do agente; comparação palavra a palavra
entre versões do texto; colunas redimensionáveis; outros editores além do VS Code; ler sessões no formato antigo
(`validator.json`).

## Não verificado

- As telas do plannotator foram lidas no código-fonte da 0.29.17, sem execução.
- `/review` como nome de skill: livre no Claude Code 2.1.335 pelo que achei; confere-se ao criar a skill.
- A página reconectar depois que o servidor volta (mesma porta, token novo): desenho, sem prova ainda.

## Desvios na implementação (2026-12-03)

O que saiu diferente do texto acima, e por quê. O formato que vale está em `docs/review.md`.

| Desvio | Motivo |
|---|---|
| `GET /api/pulso` recebe `?pasta=`, e só a página da mesma pasta conta como "esperando" | uma aba de outra sessão na mesma porta não impede o navegador de abrir |
| `respostas.json` ilegível ou de versão antiga vira `respostas.json.descartado` | não perder o que o dono respondeu |
| Onde a anotação aponta não muda depois de criada; editar troca só o tipo e o texto | o cartão cita o trecho original |
| "Mudou" e "Nova" comparam com o último envio, aprovada ou não; no selo, a aprovação vence | a seção aprovada de novo deixa de avisar |
| `Esc` sai do campo antes de fechar a galeria ou o modal | o painel segue editável com o palco aberto |
| `A`, `J`, `K`, `E` e `R` ficam desligados com a galeria ou o modal abertos | aprovar ou trocar de seção sem ver o texto seria engano |
| O HTML do markdown perde `style`, `class`, `id`, `name` e controles de formulário | o texto do agente não se passa pela interface |
| O cabeçalho da seção fica preso no topo, com o selo só para Mudou e Nova | "Espera você" já está no botão de aprovar |
| O modal do arquivo é um `div role="dialog"`, não um `<dialog>` | precisa conviver com o painel de anotações editável |
| O botão da seção cria só comentário; pergunta sobre a seção inteira só pelo servidor | um botão a menos no cabeçalho |
| `J`/`K` rolam sem animação | a seção em leitura não pisca no sumário durante a rolagem |
| "Enviado" mostra também como a rodada foi | confirma o veredito sem voltar ao terminal |
| `lib/acoes.ts` saiu; `Documento/Blocos.svelte` e `e2e/ajuda.ts` entraram | o teclado virou função pura; blocos e ajudantes eram repetidos |
