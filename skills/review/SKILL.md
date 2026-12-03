---
name: review
description: Página local de leitura em que o dono anota no trecho, decide e aprova um texto que pede o julgamento dele e não é uma entrega de código — proposta, comparação de opções, desenho, relatório com evidências. Entrega de código (branch, commit, diff) é da skill revisao
---

# review — uma leitura que pede o julgamento do dono

O `review` abre um `review.md` em três colunas: sumário, texto e anotações. O dono comenta no trecho exato,
responde às decisões, aprova seção por seção e envia. O comando imprime as respostas e sai. Formato da pasta, do
`review.md`, dos blocos e das respostas: `~/.ai-setup/docs/review.md`.

## 1. Montar a pasta

Fora do controle de versão: o scratchpad da sessão, ou uma pasta que o git do projeto já ignora.

- `review.md`: o `# título`, uma abertura de até três linhas e uma seção (`##`) por assunto que o dono julga em
  separado, a mais importante primeiro. Cada linha precisa ser necessária: é leitura obrigatória.
- O que só o dono decide vira um `:::decidir`, com a sua recomendada e a consequência de cada opção.
- O que prova o texto vai em `evidencias/`: print com largura e tema na legenda, `:::antes-depois`, `:::log` curto.
- Texto que cita código: `repositorio` e `patch` no front matter, e cada citação como link `caminho:linha`.

Feito quando `review check <pasta>` sai sem erro.

## 2. Abrir

Rode `review <pasta>` **em background**, diga ao dono em uma linha que a página abriu e quantas seções tem, e
termine o turno. Em fila sem supervisão, escreva o comando no registro da tarefa para ele abrir depois.

## 3. Aplicar

O stdout é o `respostas.json`. Código 130: ele fechou sem enviar, e o que respondeu está em
`<pasta>/respostas.json`.

- `decisoes`: registre cada escolha onde o projeto guarda decisões e siga com ela.
- Pedido aberto (`comentario`, `pergunta` ou `riscar` cuja última mensagem é do dono): atenda no texto ou no
  trabalho que o texto descreve. `joinha` é só um sinal do que está bom.
- `comentario_geral`: pedido para o texto inteiro.

Com pedido aberto, escreva `replicas.json` (uma réplica por pedido, `rodada` igual à do JSON recebido), reescreva
o `review.md` e abra de novo na mesma pasta: a página que ficou aberta recarrega sozinha.

Feito quando o JSON chega com `veredito: "aprovada"`, ou cada pedido aberto tem réplica e a página reabriu.

$ARGUMENTS
