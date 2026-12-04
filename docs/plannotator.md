# plannotator

[Plannotator](https://github.com/backnotprop/plannotator) é a tela local (127.0.0.1) em que você revisa o **plano**
que o agente propõe, antes da execução.

A revisão da **entrega** foi pilotada nele em 2026-12-03 e saiu no mesmo dia: o conteúdo do guia funcionou
(capítulos, o porquê com fonte, Conferir, Provado, Não verificado), a forma não. A entrega passou para o
[reviewnotator](reviewnotator.md), um fork podado daqui (2026-12-04). O que o piloto mostrou está em [Piloto](#piloto).

## O que usamos

| Para quê | Como |
|---|---|
| Revisar o plano antes de executar | automático: o agente sai do modo de plano e a tela abre |

Ler uma entrega, anotar um diff e pedir ajuste: `/revisao`, no [reviewnotator](reviewnotator.md). O **Inbox** está desligado
desde 2026-12-03: decisão que trava o trabalho é perguntada no chat.

## Instalar

```sh
curl -fsSL https://plannotator.ai/install.sh | bash -s -- --minimal   # só o binário
```

Use `--minimal`: o instalador completo configura hooks, skills e comandos em cada agente que encontra, e aqui
quem faz isso é o `MANIFEST`. O plugin do Claude vem declarado em `adapters/claude/settings.json`
(`plannotator@plannotator`), junto do companheiro `plannotator-run@plannotator`: um hook pequeno que encaminha
a chamada ao plugin principal no Claude Code 2.1.326 ou mais novo.

## O que este repositório governa

A ferramenta do Inbox e o lembrete dela ficam desligados: o lembrete entrava em todo turno, e a entrega passou
para o `review`. Aberto à mão, o Inbox ainda conectaria os agentes que encontra e escreveria uma nota nas
instruções de cada um. Esses arquivos são links para `adapters/` e para o `GLOBAL.md`, então as duas coisas
ficam bloqueadas por variável.

| O quê | Onde | Efeito |
|---|---|---|
| `"inboxTool": false` | `adapters/plannotator/config.json` → `~/.plannotator/config.json` | nenhum harness carrega a ferramenta `plannotator_inbox`, e o lembrete some com ela |
| `PLANNOTATOR_INBOX_NOTES=0` | `env` do `settings.json` do Claude e `adapters/shell/aliases.sh` | o Inbox não escreve nota nas instruções dos agentes |
| `PLANNOTATOR_INBOX_CONNECT=0` | idem | o Inbox não registra MCP nos agentes por conta própria |
| `PLANNOTATOR_SHARE=disabled` e `"share": "disabled"` | idem, e `~/.plannotator/config.json` | sem link de compartilhamento: nada sobe para fora da máquina |

O `config.json` é `copy` no `MANIFEST`, porque a tela do plannotator o reescreve. O `doctor.sh` o compara só em
`share` e `inboxTool`; quando diferem, o comando que ele imprime mescla essas duas chaves e mantém o resto do
arquivo. Ele também acusa variável faltando e nota do Inbox em arquivo de instrução.

Para religar o Inbox: `"inboxTool": true` em `adapters/plannotator/config.json`, o comando de aplicar que o
`doctor.sh` imprime, `plannotator inbox --open` e reiniciar o Claude Code.

Duas coisas o plannotator faz sozinho, fora dessas chaves. Ele instala o companheiro no Claude
(`claude plugin install plannotator-run@plannotator`), o que muda `enabledPlugins` no `settings.json` vivo; a
referência já declara o plugin, então o `doctor.sh` não acusa. E ele confere se há versão nova. Para bloquear:
`PLANNOTATOR_SKIP_CLAUDE_PLUGIN_UPDATE=1` (plugins do Claude) e `PLANNOTATOR_UPDATE_CHECK=0` (checagem de versão
e atualização).

## Privacidade

- Tudo fica em `~/.plannotator/`; o que o Inbox guardou enquanto esteve ligado está em `inbox/projects/`, em
  arquivos JSONL.
- Ask AI e o Guided Review gerado pela tela rodam pelo `claude` local, na conta em que ele já está logado.
- Um guia exportado como HTML carrega o visualizador de `guides.show`; o conteúdo do guia não sai da máquina.
- Uma vez por dia cada ferramenta do plannotator manda um ping anônimo (nome, versão, semanas de uso).
  `NO_ANON_PING=1` desliga; este repositório deixa o ping como vem, ligado.

## Limites conhecidos

- A tela é em inglês.
- A ferramenta do Inbox só muda quando o Claude Code reinicia: sessão já aberta continua com ela até fechar.

## Piloto

Rodou em 2026-12-03, com 10 PRs de um projeto revisados pelo `/revisao` em Guided Review, e fechou no mesmo dia com a
decisão do dono: **evoluir o validator, renomeado para review, em vez de adotar o plannotator para
a entrega**. O plannotator segue na revisão do plano.

O que pesou:

| Lacuna | Onde aparecia |
|---|---|
| O texto do guia fica numa coluna estreita | Inbox |
| O guia fica a dois cliques do diff (**Guide** → **Previous guides**), sem link que abra direto nele | tela de revisão |
| O patch inteiro tem de ir numa chamada de ferramenta | `submit_guide` |
| `plannotator guide import` nunca substitui um guia, e a CLI não apaga guia salvo | guia salvo |
| Cada arquivo entra em um capítulo só, então "um capítulo por commit" raramente existe | Guided Review |

O que o review levou daqui: as três colunas (sumário, texto, anotações), comentar, riscar e aprovar por seleção,
os rótulos do capítulo e os valores dos tokens de tema. Em 2026-12-04 o review v1 deu lugar ao
[reviewnotator](reviewnotator.md), um fork podado do plannotator (atribuição no `NOTICE` dele).

Decisões que o piloto deixou:

| Decisão | Situação |
|---|---|
| Aposentar o validator | não: virou o `review` |
| Abrir um fork | sim, em 2026-12-04: o [reviewnotator](reviewnotator.md) |
| Ligar os outros harnesses ao Inbox | sem efeito: o `review` é um comando, e qualquer harness o roda |
| Desligar o Inbox ou mantê-lo só para decisões | desligado em 2026-12-03: resposta do dono na revisão da entrega do `review` |
| Gerar a revisão sozinha ao fim de todo trabalho | aberta |
