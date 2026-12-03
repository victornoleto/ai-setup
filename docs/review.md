# review

Página local (127.0.0.1) em que você lê, anota e aprova o que um agente entregou. O agente escreve uma **pasta de
sessão** com um `review.md` e as evidências, roda `review <pasta>` e espera. Você lê em três colunas (sumário,
texto, anotações), comenta no trecho exato, aprova seção por seção e clica em **Enviar**. O comando imprime as
respostas no stdout e sai; a página fica aberta esperando a versão seguinte.

Este arquivo é a única fonte do formato. Spec: [`review/docs/specs/2026-12-03-review-design.md`](../review/docs/specs/2026-12-03-review-design.md) ·
layout: [`review/DESIGN.md`](../review/DESIGN.md) · exemplo completo:
[`review/fixtures/sessao-exemplo/`](../review/fixtures/sessao-exemplo/review.md).

Duas skills montam a pasta: `/revisao [alvo]` para uma entrega de código (branch, commit, intervalo) e `/review`
para qualquer outro texto que peça o seu julgamento.

## Uso

```sh
review <pasta> [--port N] [--no-open]   # abre o navegador e espera o Enviar
review check <pasta>                    # só confere a pasta; um erro por linha
```

| Situação | stdout | Código |
|---|---|---|
| Enviar | `respostas.json` em uma linha | 0 |
| `check` sem erro | nada | 0 |
| Porta de `--port` ocupada | nada (mensagem em stderr) | 1 |
| Pasta inválida | nada (erros em stderr: `linha 12: …` ou `secoes[2].blocos[1].arquivo: não existe`) | 2 |
| `Ctrl-C` / SIGTERM | nada; o que já foi respondido continua em `respostas.json` | 130 |

A URL vai para o stderr (`review: http://127.0.0.1:PORTA/`). A porta é a de `--port`; sem ele, a de `.porta` (a
da rodada anterior) se estiver livre; senão uma livre.

**Para um agente:** rode `review <pasta>` em background e leia o stdout quando o processo terminar.

## Pasta de sessão

Fora do controle de versão: o scratchpad da sessão, ou uma pasta que o git do projeto já ignora.

```
<pasta>/
  review.md        o agente escreve
  evidencias/      imagens, vídeos, logs e o patch do alvo; o servidor só serve daqui
  replicas.json    o agente escreve da rodada 2 em diante: a resposta a cada anotação
  respostas.json   só o review escreve
  .porta           a porta usada, para a rodada seguinte abrir na mesma
```

Um `respostas.json` ilegível ou de versão antiga não é apagado: vira `respostas.json.descartado`.

## `review.md`

Até 1 MB. Três partes, nesta ordem: front matter (opcional), o título (`#`, exatamente um) e as seções (`##`, ao
menos uma). Só cabeçalho ATX (`#`); cabeçalho dentro de bloco de código não conta.

```markdown
---
repositorio: /var/www/victor/app
alvo: develop..feat/login
patch: evidencias/alvo.diff
veredito: aprovar depois de 1 conferência
---
# Login aceita e-mail com maiúscula

## Resumo

**Problema:** o login recusava `Ana@x.com`. **Como foi resolvido:** o e-mail é normalizado antes da consulta.
**O que conferir:** o formulário em 390 px.

## a1b2c3d Normaliza o e-mail antes da consulta

**O que mudou:** … **Por quê:** … (card 412)

Principal alteração: [auth/login.py:42](auth/login.py:42).

![Login, 1440, claro](evidencias/login.png)

:::antes-depois
antes: evidencias/antes.png
depois: evidencias/depois.png
legenda: Formulário, 390, claro
:::

### Conferir

Entrar com `Ana@x.com`.

## Decisões

:::decidir
Mensagem de erro quando o e-mail não existe?

Hoje a tela diz "e-mail não cadastrado".

- [ ] genérica — não revela se a conta existe
- [ ] específica
Recomendada: genérica
:::
```

### Front matter

Entre duas linhas `---`, no topo, em `chave: valor`, uma por linha. Chave desconhecida é erro.

| Chave | Regra | Para quê |
|---|---|---|
| `repositorio` | caminho absoluto de uma pasta que existe | botão "Abrir no editor" do modal |
| `alvo` | texto, ≤ 120 | rótulo no topo (`develop..feat/login`) |
| `patch` | arquivo em `evidencias/`, diff unificado, ≤ 5 MB | alimenta o modal do arquivo |
| `veredito` | texto, ≤ 160 | o veredito do agente, mostrado sob o título |

O título da página é o `#`. Gere o patch com `git -c core.quotepath=false diff <de> <até> > evidencias/alvo.diff`,
para caminho com acento sair legível.

### Seções

- `##` abre uma **seção**, a unidade de aprovação. `###` a `######` são subtítulos; só o `###` entra no sumário.
- O texto entre o `#` e o primeiro `##` é a **abertura**: aparece no topo, aceita anotação (seção `inicio`) e não
  se aprova.
- **Id** da seção: o título em minúsculas, sem acento, com o que não é letra ou número trocado por `-`, até 64
  caracteres; repetido ganha `-2`, `-3`. Numa revisão de branch o título começa pelo hash curto do commit, o que
  mantém o id entre rodadas.
- **Hash** da seção: sha256 do markdown dela mais o de cada arquivo de evidência que ela cita. Seção com o mesmo
  id e o mesmo hash continua aprovada na rodada seguinte.

### Blocos

O corpo de cada seção vira uma lista ordenada de blocos; a anotação cita o índice do bloco.

| Bloco | Como se escreve | Na tela |
|---|---|---|
| `md` | markdown comum (GFM), inclusive bloco de código | texto anotável |
| `imagem` | `![legenda](evidencias/x.png)` sozinha na linha (png, jpg, jpeg, webp, gif, svg) | miniatura que abre a galeria, com região anotável |
| `diff` | bloco de código ` ```diff `, ou `:::diff` com `arquivo:` | diff anotável por linha |
| `log` | `:::log` com `arquivo:` (texto ≤ 1 MB) | bloco mono com rolagem própria, anotável |
| `antes-depois` | `:::antes-depois` com `antes:` e `depois:` | lado a lado; na galeria, "Lado a lado" e "Deslizante" |
| `video` | `:::video` com `arquivo:` (mp4, webm) | vídeo com controles |
| `decidir` | `:::decidir` | cartão de pergunta com opções |

Um bloco `:::nome` vai até a linha `:::`. Nos blocos de evidência o corpo é `chave: valor`, e toda evidência aceita
`legenda:` (≤ 120). Todo arquivo fica dentro de `evidencias/` (sem `..`, sem symlink para fora) e precisa existir.
Imagem no meio de um parágrafo é erro.

`decidir`: a primeira linha é a pergunta (≤ 160); as linhas até a primeira opção são o contexto (≤ 600); 2 a 9
opções `- [ ] rótulo` (≤ 160), com ` — detalhe` opcional (≤ 300); `Recomendada:` repete um rótulo, no máximo uma, e
aparece primeiro. O id da decisão é o slug da pergunta, e o da opção, o slug do rótulo.

HTML dentro do markdown é filtrado: sem `style`, `class`, `id`, botão, campo, imagem ou script. O texto do agente
não se passa pela interface.

### Links

- `http(s)://…` abre em outra aba.
- `#id-da-secao` rola até a seção.
- Qualquer outro destino é **link de código**: `caminho`, `caminho:linha` ou `caminho:de-ate`, relativo ao
  repositório, sem `..` e sem `/` no começo, como `[auth/login.py:42](auth/login.py:42)`. Caminho com espaço vai
  entre `<…>`. Abre o modal do arquivo. Destino fora desse formato é erro no `check`.

## A página

- **Topo:** repositório e alvo, a rodada (da 2 em diante), "N de M seções aprovadas", "Salvo às hh:mm", tema e o
  botão primário, que diz **Aprovar entrega** sem pedido aberto nem decisão sem resposta e **Enviar anotações**
  quando há. Os dois abrem o Resumo.
- **Sumário (esquerda):** uma linha por seção, com o estado em ícone e palavra (Espera você, Aprovada, Mudou,
  Nova) e a contagem de anotações. A seção em leitura acompanha a rolagem.
- **Leitura (centro):** o documento inteiro, com **Comentar** e **Aprovar seção** no cabeçalho de cada seção.
- **Anotar:** selecione uma palavra, uma frase ou um trecho dentro de um bloco e use a barra: **Comentar `C`**
  (pedido de ajuste), **Perguntar `Q`** (dúvida; o código fica como está), **Riscar `D`** (tirar o trecho),
  **Joinha `L`** (está bom) ou um rótulo rápido. No diff, clique no número da linha e use `Shift`+clique para
  estender. Na imagem ampliada, `G` e arraste um retângulo.
- **Modal do arquivo:** um link de código abre o diff daquele arquivo no patch, na linha citada, com anotação por
  linha, um comentário sobre o arquivo, anterior e próximo arquivo, e **Abrir no editor**
  (`vscode://file/<repositorio>/<caminho>:<linha>`, só com `repositorio`). Arquivo fora do patch: "Sem alteração
  neste alvo". Linha fora do patch: uma nota acima do diff, e o editor continua indo para a linha citada.
- **Anotações (direita):** os cartões da seção em leitura e depois os das outras, cada um com a conversa; no fim,
  o comentário geral. Da rodada 2 em diante a resposta do agente traz o estado em palavra (Feito, Respondido,
  Pendente) e o commit, e o campo "Responder" reabre o pedido.
- **Resumo (`R`):** a frase "Vai como: aprovada / com mudanças pedidas / pendente", as contagens, a lista dos
  pedidos abertos e o comentário geral. Sem pedido aberto, **Aprovar as N seções que faltam**.
- **Tela estreita (≤ 720 px):** o sumário vira o botão "Seção 3 de 7" e as anotações, a faixa de baixo.

Nenhum estado depende de cor: todo selo é ícone + palavra.

## Teclado

| Tecla | Faz |
|---|---|
| `J` / `K` | seção seguinte / anterior |
| `A` | aprova a seção em leitura e vai à próxima não aprovada; sem nenhuma, abre o Resumo |
| `C` `Q` `D` `L` | com seleção: comentar, perguntar, riscar, joinha |
| `E` | amplia a primeira evidência da seção; na galeria, `←` `→` trocam e `G` marca região |
| `←` `→` | no modal: arquivo anterior e próximo |
| `R` | Resumo |
| `Esc` | cancela o popover, descarta a seleção, sai do campo, fecha modal ou galeria, volta do Resumo, nessa ordem |
| `Ctrl+Enter` | no popover ou no campo: grava · no Resumo: envia |

Dentro de um campo de texto só `Esc` e `Ctrl+Enter` valem; o pé do sumário diz "Teclado ativo" ou "Teclado
pausado". Com a galeria ou o modal abertos, `A`, `J`, `K`, `E` e `R` ficam desligados.

## Saída: `respostas.json` (versão 3)

A mesma linha que sai no stdout ao Enviar. Schema: [`review/schema/respostas.v3.json`](../review/schema/respostas.v3.json).

```json
{ "versao": 3, "rodada": 1, "enviado_em": "…", "veredito": "mudancas", "comentario_geral": "",
  "secoes":   { "a1b2c3d-normaliza-o-e-mail-antes-da-consulta": { "estado": "aprovada", "hash": "…", "em": "…", "rodada": 1 } },
  "lido":     { "a1b2c3d-normaliza-o-e-mail-antes-da-consulta": "…" },
  "decisoes": { "mensagem-de-erro-quando-o-e-mail-nao-existe": { "opcao": "generica", "texto": "", "em": "…", "rodada": 1 } },
  "anotacoes": [ {
      "id": "a…", "tipo": "comentario", "secao": "a1b2c3d-normaliza-o-e-mail-antes-da-consulta", "bloco": 0, "arquivo": null,
      "trecho": "antes da consulta", "ancora": { "de": 120, "ate": 137 },
      "conversa": [ { "de": "dono", "texto": "E o e-mail com espaço no fim?", "rodada": 1, "em": "…" } ] } ] }
```

- **`veredito`**, calculado no envio: `aprovada` (toda seção aprovada, nenhum pedido aberto, toda decisão
  respondida), `mudancas` (há pedido aberto), `pendente` (o resto).
- **`secoes`:** só a aprovada tem chave. **`lido`:** os hashes de todas as seções no último envio; é o que diz
  "Mudou" e "Nova" na rodada seguinte.
- **`decisoes`:** `opcao` (o slug da opção) ou `texto` (resposta por escrito); decisão sem resposta não tem chave.
- **Anotação**, quatro tipos:

  | `tipo` | Significa | Texto | É pedido |
  |---|---|---|---|
  | `comentario` | pedido de ajuste | obrigatório | sim |
  | `pergunta` | dúvida; o código fica como está | obrigatório | sim |
  | `riscar` | tirar o trecho | opcional | sim |
  | `joinha` | isto está bom | opcional | não |

- **Onde a anotação aponta**, um destes:
  - num trecho do documento: `secao` e `bloco`, mais `trecho` e `ancora` (deslocamento em caracteres no texto do
    bloco), ou `linhas` (`arquivo`, `lado`, `de`, `ate`) num bloco de diff, ou `regiao` (`x`, `y`, `w`, `h` em
    fração) numa imagem;
  - na seção inteira: só `secao`, com `bloco` e `arquivo` nulos (comentário ou pergunta);
  - no modal: `arquivo`, com `linhas` ou sem (comentário sobre o arquivo), e a `secao` de onde o modal foi aberto.

  `secao` é `inicio` quando a anotação está na abertura.
- **`conversa`:** as mensagens do dono e do agente, em ordem. **Pedido aberto** é a anotação que é pedido e cuja
  última mensagem não é do agente.
- Limites: texto ≤ 20.000, trecho ≤ 4.000, 500 anotações.

## Rodadas e `replicas.json`

1. O agente escreve a pasta, roda `review check` e abre `review <pasta>` em background.
2. Você lê, anota, aprova e envia. O comando imprime o JSON e sai. A página mostra "Enviado. Esperando a versão
   nova." e consulta o servidor a cada 1,5 s.
3. O agente aplica cada pedido, escreve `replicas.json`, reescreve o `review.md` e o patch, e roda
   `review <pasta>` de novo. A rodada soma 1 e o servidor volta na mesma porta.
4. A página recarrega sozinha: a resposta do agente aparece em cada cartão; seção cujo texto mudou perde a
   aprovação e ganha "Mudou"; seção igual continua aprovada; seção que não existia ganha "Nova". Anotação cujo
   trecho saiu do texto fica no painel com o aviso "O trecho não está mais no texto".
5. Sem pedido aberto, com tudo aprovado e decidido, o envio sai com `veredito: "aprovada"`.

Aba fechada entre as rodadas: o comando espera 3 s por uma página aberta e, sem ela, abre outra aba.

```json
{ "rodada": 1,
  "replicas": { "a…": { "estado": "feito", "texto": "Passou a aparar.", "commit": "9f8e7d6" } } }
```

`rodada` é o `rodada` do JSON a que o arquivo responde. A chave de cada réplica é o `id` da anotação. `estado`:
`feito`, `respondido` ou `pendente`; `texto` obrigatório; `commit` opcional (7 a 40 hexadecimais). Arquivo de outra
rodada, id que não existe ou estado fora da lista: erro no `check` e ao abrir. Apague o `replicas.json` antigo ou
reescreva-o a cada rodada.

## Segurança

Só `127.0.0.1`. `Host` precisa ser `127.0.0.1:<porta>` ou `localhost:<porta>`; escrita (`PUT`, `DELETE`, `POST`)
exige `Origin` local e o token que o servidor injeta na página, novo a cada subida. Evidência só de dentro de
`evidencias/` (sem `..`, sem symlink para fora). CSP sem rede externa; fontes empacotadas. O markdown passa por
`DOMPurify`. `respostas.json` é escrito de forma atômica.

## Limites conhecidos

A primeira entrega real (2026-12-03, a do próprio `review`) foi aprovada na rodada 1, sem anotação. Anotar,
abrir o modal e a rodada 2 estão provados só pelos testes e2e, no Chromium.

- No modal, a barra de anotar passa por cima da coluna de anotações quando a linha do diff é larga.
- Se outro programa ocupa a porta de `.porta` entre as rodadas, o servidor sobe em outra: a aba antiga não
  recarrega e o comando abre uma aba nova.
- **Aprovar as N seções que faltam** aprova também seção marcada Mudou ou Nova, sem passar por ela.
- Sem prova: `vscode://` abrir o editor, outro navegador, leitor de tela, seleção por toque.

## Desenvolvimento

```sh
python3 -m unittest discover -s review/tests -t review   # da raiz do ai-setup
cd review/web && npm install
npm test            # vitest: regras, estado, teclado, markdown
npm run check       # svelte-check
npm run build       # gera dist/ (versionado) e dist/src.hash; o doctor acusa dist velho
npx playwright test # e2e a 1440 e a 390; roda contra dist/, então compile antes
```

`npm run dev` usa o Vite com proxy para um `review <pasta> --no-open --port 49400` já rodando
(`REVIEW_DEV_PORT` muda a porta).

Os valores dos tokens de tema vieram do plannotator (Apache-2.0): [`review/LICENSE.plannotator`](../review/LICENSE.plannotator).
