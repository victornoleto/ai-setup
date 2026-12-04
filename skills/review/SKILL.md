---
name: review
description: Página local de leitura em que o dono anota no trecho, decide e aprova um texto que pede o julgamento dele e não é uma entrega de código — proposta, comparação de opções, desenho, relatório com evidências. Entrega de código (branch, commit, diff) é da skill revisao
---

# review — uma leitura que pede o julgamento do dono

O `reviewnotator` abre um `review.md` em três colunas: sumário, texto e anotações. O dono comenta no trecho
exato, responde às decisões e envia uma decisão para o texto inteiro. O comando imprime as respostas e sai.
Formato da pasta, do `review.md`, dos blocos e das respostas (contrato em inglês):
`/var/www/victor/produtos/reviewnotator/docs/format.md`.

## 1. Montar a pasta

Fora do controle de versão: o scratchpad da sessão, ou uma pasta que o git do projeto já ignora.

- `review.md`: o `# título`, uma abertura de até três linhas e uma seção (`##`) por assunto que o dono julga em
  separado, a mais importante primeiro. Cada linha precisa ser necessária: é leitura obrigatória.
- O que só o dono decide vira um bloco `:::question` (`id:`, a pergunta, uma opção `- [ ]` por escolha com a
  consequência, e `Recommended:` com a sua).
- O que prova o texto vai em `evidence/`: print com largura e tema na legenda, antes e depois lado a lado na mesma
  linha, saída curta num bloco de código.
- Texto que cita código: `repository` e `patch` no front matter, e cada citação como link `caminho:linha`.

Feito quando `reviewnotator check <pasta>` sai sem erro.

## 2. Abrir

Rode `reviewnotator <pasta>` **em background**, diga ao dono em uma linha que a página abriu e quantas seções
tem, e termine o turno. Em fila sem supervisão, escreva o comando no registro da tarefa para ele abrir depois.

## 3. Aplicar

O stdout é o `responses.json`. Código 130: ele fechou sem enviar, e nada foi gravado.

- `answer`: registre cada escolha onde o projeto guarda decisões e siga com ela.
- Pedido aberto (`comment`, `delete`, `reply` ou um `label` que pede algo): atenda no texto ou no trabalho que o
  texto descreve. O 👍 é só um sinal do que está bom.
- `general_comment`: pedido para o texto inteiro.

Com pedido aberto, escreva `replies.json` (`{annotation, status: done|answered|declined, text}`, uma por pedido),
reescreva o `review.md` e abra de novo na mesma pasta.

Feito quando o JSON chega com `verdict: "approved"`, ou cada pedido aberto tem réplica e a página reabriu.

$ARGUMENTS
