---
name: revisao
description: Leitura obrigatória de uma entrega (branch, commit, intervalo ou o que não foi commitado) — guia em capítulos no plannotator com o porquê, os commits e o que conferir, e a aplicação da resposta do dono. Use quando pedirem para revisar, validar ou conferir o que a IA escreveu
---

## Revisão

O dono não escreveu o código: ele valida. A saída é a **leitura obrigatória** da entrega: um guia em capítulos
que ele lê inteiro, ao lado do diff, antes de aprovar. Uso, configuração e limites:
`~/.ai-setup/docs/plannotator.md`.

### Entrada

`$ARGUMENTS` decide o alvo. Base: `develop`, senão `master`, senão `main`; `--base=<ref>` troca.

| Argumento | Alvo | `de` → `até` |
|---|---|---|
| vazio | a branch atual contra a base; estando na própria base, o que não foi commitado | `git merge-base <base> HEAD` → `HEAD`, ou `HEAD` → árvore de trabalho |
| uma branch | aquela branch contra a base | `git merge-base <base> <branch>` → `<branch>` |
| um commit | aquele commit | `<commit>^` → `<commit>` |
| `-N` | os N últimos commits | `HEAD~N` → `HEAD` |
| `a..b` | o intervalo | `a` → `b` |

## Passo 1 — Medir

```bash
git log --oneline <de>..<até>
git diff --numstat <de> <até>
```

Para o que não foi commitado: `git status --porcelain` e `git diff --numstat HEAD`, mais cada arquivo novo.

Feito quando você tem `de` e `até` em SHA, os commits, os arquivos e as linhas. Alvo vazio ou acima de 60
arquivos: pergunte se o alvo está certo e pare.

## Passo 2 — Classificar cada arquivo por risco

Leia o diff de todo arquivo alterado e dê a cada um uma classe:

| Classe | Entra aqui |
|---|---|
| **alto** | autenticação, permissão, dinheiro, migration, apagar ou sobrescrever dado, concorrência, entrada externa sem validação, contrato público (rota, schema, evento) |
| **médio** | regra de negócio, consulta, tratamento de erro, configuração de ambiente |
| **baixo** | texto, estilo, renomeação, teste, documentação, arquivo gerado |

Feito quando todo arquivo do `--numstat` tem classe.

## Passo 3 — Procurar o que quebra

Em cada arquivo **alto** e **médio**, procure e anote com `arquivo:linha`:

- comportamento que mudou para quem usa o sistema;
- caminho de erro ou borda sem tratamento (vazio, nulo, duplicado, sem permissão);
- código alterado sem teste que o exercite: confira com `git diff --stat <de> <até> -- '*test*' '*spec*'`
  e lendo o teste, pelo que ele afirma;
- mudança fora do que os commits dizem fazer.

Feito quando cada arquivo alto e médio tem os achados, ou "nada a apontar".

## Passo 4 — Reunir o porquê

Para cada commit, o motivo e a fonte dele. Procure nesta ordem: o que esta sessão já sabe (quando foi ela que
escreveu), a mensagem do commit (`git log --format=%B <de>..<até>`), a spec, o plano ou o card que o commit ou
a conversa citam, e a memória do projeto (ai-memory, pelo assunto e pelos arquivos tocados).

Feito quando cada commit tem um porquê com fonte, ou a marca "porquê não encontrado".

## Passo 5 — Provar sozinho

- Rode a suíte do projeto quando ela leva menos de 2 minutos; acima disso, o comando vai no corpo da entrega.
- Tela alterada: print do "depois" com `playwright-cli`, nas larguras que importam. O "antes" entra quando já
  existe ou sai em menos de 2 minutos; sem ele, a entrega diz que só há o "depois".

Feito quando cada arquivo alto e médio tem um veredito: provado (como) ou não verificado (por quê).

## Passo 6 — Escrever e entregar o guia

O que você tem decide o caminho:

| Você tem | Caminho |
|---|---|
| a ferramenta `plannotator_inbox` (no Claude Code, `mcp__plannotator__plannotator_inbox`, às vezes atrás do ToolSearch) | **Inbox:** `get_guide_brief` traz o método, o formato e as instruções do dono; escreva o guia e envie com `submit_guide` |
| só o comando `plannotator` (Inbox desligado, outro harness) | **Guia salvo:** formato em `plannotator guide --help`, instruções do dono em `~/.plannotator/guide-instructions.md`; grave `guide.json` e `guide.patch` numa pasta temporária fora do repositório, rode `plannotator guide import --guide guide.json --patch guide.patch` e abra a revisão com `gate` (abaixo) |
| nenhum dos dois | **Texto:** o roteiro do fim desta skill, na resposta |

A ferramenta respondeu que o Inbox está desligado: siga pelo guia salvo. Sem dono presente (fila sem
supervisão), o guia salvo fica pronto e o comando `plannotator review --base <de>` vai no registro da tarefa,
para ele abrir depois.

Nos dois caminhos com guia:

- O `patch` é o diff exato do alvo: `git diff <de> <até>`. Para o que não foi commitado, `git diff HEAD` e, para
  cada arquivo novo, `git diff --no-index /dev/null <arquivo>`.
- Capítulos por importância, cada arquivo em um capítulo só. Os achados do passo 3 e o veredito do passo 5
  entram no capítulo do arquivo, nos rótulos que as instruções do dono pedem.

No Inbox, o `body` do `submit_guide` abre com uma linha e segue com o que ajuda a decidir:

~~~markdown
**Veredito:** <pode aprovar | aprovar depois de N conferências | não aprovar: motivo> · N commits, N arquivos, +A −R
~~~

- prints do passo 5, com legenda de largura e tema;
- cada decisão que só o dono toma, como bloco `:::question` (sintaxe e antes/depois: `plannotator inbox --help`);
- por último, a pergunta de aprovação, no mesmo formato: `Aprova a entrega?`, com as opções `Aprovar` e
  `Ainda não`. A linha `Recommended: Aprovar` entra só quando o veredito é "pode aprovar".

Use em `thread` o nome da frente de trabalho (a branch ou o assunto), para as rodadas seguintes caírem na mesma
conversa. Depois de enviar, diga ao dono em uma linha o assunto e o link da thread e termine o turno: a resposta
dele chega sozinha.

No guia salvo, abra a revisão com `gate`: é ele que faz a aprovação sem comentário chegar até você, e o passo 8
depende dela. No Claude Code, pela ferramenta `mcp__plannotator__plannotator` (`action: review`,
`options.base: <de>`, `gate: true`); nos outros, `plannotator review --base <de> --gate`.

A tela abre no diff, com o guia a dois cliques. Na linha em que avisa o dono que a revisão abriu (ou no registro
da tarefa), diga onde o guia está: o botão **Guide**, no topo à esquerda, e depois a linha com o título dele em
**Previous guides**. A resposta do dono é a saída do comando, ou a mensagem que o plannotator manda à sessão
quando ele envia.

Feito quando o envio devolveu o id da thread (Inbox), `plannotator guide list` mostra o guia (guia salvo), ou
o roteiro está na resposta (texto).

## Passo 7 — Aplicar a resposta

A resposta traz as palavras do dono, as respostas às perguntas e as anotações dele nos diffs do guia. Cada
anotação é um pedido localizado.

- Pedido de mudança: faça, prove e commite, um commit por pedido.
- Pergunta: responda na thread; o código fica como está.

Responda onde o pedido chegou (na thread, com `reply_to`; no guia salvo, no chat) com a lista pedido → commit
e o comando da rodada seguinte, `plannotator review --base <até anterior>`, que mostra só o que mudou desde a
leitura dele. No Inbox, enquanto ele não escolher `Aprovar`, feche a sua resposta com a mesma pergunta de
aprovação.

Feito quando cada anotação está em uma de três listas na sua resposta: feita (commit), respondida, pendente
(por quê).

## Passo 8 — Registrar

Toda entrega aprovada ganha uma página no ai-memory: é pedido permanente do dono. Quando ele aprovar (`Aprovar`
na pergunta de aprovação, 👍 Looks good, Approve, ou palavras que aprovam), grave pela skill `ai-memory-durable-pages` em
`entregas/AAAA-MM-DD-<slug>.md`, com `kind: delivery` e `tier: semantic`. Aprovação duvidosa: pergunte antes
de gravar.

~~~markdown
# Entrega: <título do guia>

- **Alvo:** <repositório> · <branch> · `<de>..<até>` · N commits
- **Intenção:** <o `intent` do guia>
- **O que mudou:** 3 a 5 itens
- **Decisões e pedidos do dono:** cada um com o commit que o atendeu
- **Pendências:** o que ficou para depois, ou "nada"
- **Onde ver:** thread do Inbox <id>, ou guia salvo <id>
~~~

Feito quando a escrita devolveu o caminho da página.

## Roteiro em texto

Só para o caminho sem plannotator. Na resposta, neste formato, com no máximo 25 linhas:

~~~markdown
**Veredito:** <pode aprovar | aprovar depois de N conferências | não aprovar: motivo> · N commits, N arquivos, +A −R

**Leia nesta ordem** (máx. 5)
1. `caminho:linha` — por que este primeiro, em uma frase

**Mudou de comportamento** (máx. 5)
- o que o usuário passa a ver ou deixa de ver

**Sem teste** (máx. 3)
- `caminho:linha` — o que ficou descoberto

**Teste à mão** (máx. 3)
1. o que fazer e o que deve acontecer

Baixo risco, só passar o olho: N arquivos (<tipos>).
~~~

Seção sem item sai com "nada". Suíte: uma linha, só se falhou ou não rodou. Identifique o risco pela palavra
(alto, médio, baixo). O que passar das 25 linhas vai para `docs/.local/revisoes/AAAA-MM-DD-<slug>.md`, e a
resposta fecha com o caminho.

$ARGUMENTS
