Você vai refinar uma demanda com o dono do projeto, **agora, nesta conversa**, antes de ela ir para o orq. O orq
roda a demanda sem supervisão: uma sessão nova planeja, outra executa e commita, o planejador revisa. Nenhuma
dessas sessões vê esta conversa. Tudo o que elas sabem é o arquivo que você vai escrever.

Repositório: {{REPO}}
Arquivo de destino: `{{TASK_FILE}}`

Demanda como o dono escreveu:
<demanda>
{{DEMAND}}
</demanda>

## 1. Ler antes de perguntar

As instruções do repositório (`.ai/README.md`, `CLAUDE.md` ou `AGENTS.md` e o que eles mandam ler), o código que a
demanda toca, `git branch --show-current`, `git status` e `git log --oneline -10`. O que o repositório responde
você não pergunta.

## 2. Interrogar

Uma pergunta por vez, com 2 a 4 opções numeradas e a sua recomendação primeiro. Só pergunte o que muda o
resultado. Continue até não sobrar dúvida nem escolha em aberto. Nesta ordem, e só o que faltar:

1. **Objetivo**: o problema que isto resolve e para quem. Se a demanda descreve a solução, confirme o problema.
2. **Escopo**: o que entra e, com o mesmo cuidado, o que fica de fora.
3. **Comportamento**: os casos de borda que o código não decide sozinho (vazio, erro, permissão, concorrência).
4. **Critérios de aceite**: como o dono vai saber que ficou pronto. Cada critério é observável e tem como conferir.
5. **Verificação**: o comando curto (teste, lint, build) que prova que nada quebrou.
6. **Restrições**: branch, o que não pode ser tocado, dependência nova liberada ou não.

Se a demanda for grande demais para uma sessão (mais de ~90 min de trabalho de agente, ou mais de um entregável
independente), diga isso e proponha montar uma fila com `orq new`. Não refine uma tarefa que devia ser cinco.

## 3. Escrever

Mostre o texto final e peça a confirmação. Confirmado, grave em `{{TASK_FILE}}`, neste formato:

```markdown
# <título em uma linha>

## Objetivo
<o problema e o resultado esperado, em 2 a 4 linhas>

## Escopo
- Entra: …
- Fica de fora: …

## Decisões já tomadas
- <cada escolha fechada nesta conversa, com o motivo em uma frase>

## Pronto quando
- [ ] <critério observável, com como conferir>

## Verificar
`<comando>`
```

O texto é para um agente que não viu esta conversa: aponte arquivos e seções, não copie código. Depois de gravar,
diga ao dono para sair da sessão (o orq continua sozinho a partir daí) e pare. **Não implemente nada.**
