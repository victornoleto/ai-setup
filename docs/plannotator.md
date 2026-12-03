# plannotator

[Plannotator](https://github.com/backnotprop/plannotator) é a tela local (127.0.0.1) em que você revisa o **plano**
que o agente propõe, antes da execução.

A revisão da **entrega** foi pilotada nele em 2026-12-03 e saiu no mesmo dia: o conteúdo do guia funcionou
(capítulos, o porquê com fonte, Conferir, Provado, Não verificado), a forma não. A entrega passou para o
[review](review.md), que copiou o layout e as interações daqui. O que o piloto mostrou está em [Piloto](#piloto).

## O que usamos

| Para quê | Como |
|---|---|
| Revisar o plano antes de executar | automático: o agente sai do modo de plano e a tela abre |
| Decisão que trava o trabalho, com você longe do chat | **Inbox**: o agente manda a pergunta e a sua resposta volta à sessão |

Ler uma entrega, anotar um diff e pedir ajuste: `/revisao`, no [review](review.md).

## Instalar

```sh
curl -fsSL https://plannotator.ai/install.sh | bash -s -- --minimal   # só o binário
PLANNOTATOR_INBOX_NOTES=0 PLANNOTATOR_INBOX_CONNECT=0 plannotator inbox --open   # liga o Inbox, uma vez
```

Use `--minimal`: o instalador completo configura hooks, skills e comandos em cada agente que encontra, e aqui
quem faz isso é o `MANIFEST`. O plugin do Claude vem declarado em `adapters/claude/settings.json`
(`plannotator@plannotator`), junto do companheiro `plannotator-run@plannotator`: um hook pequeno que encaminha
a chamada ao plugin principal no Claude Code 2.1.326 ou mais novo. Depois de ligar o Inbox, reinicie o Claude
Code: a ferramenta `plannotator_inbox` só entra na partida.

## O que este repositório governa

Ao ligar, o Inbox conecta os agentes que encontra e escreve uma nota nas instruções de cada um. Esses arquivos
são links para `adapters/` e para o `GLOBAL.md`, então a nota sujaria o repositório e entraria em todo turno.
O lembrete padrão ainda pede ao agente que seja proativo no Inbox, o oposto de uma leitura obrigatória.

| O quê | Onde | Efeito |
|---|---|---|
| `PLANNOTATOR_INBOX_NOTES=0` | `env` do `settings.json` do Claude e `adapters/shell/aliases.sh` | o Inbox não escreve nota nas instruções dos agentes |
| `PLANNOTATOR_INBOX_CONNECT=0` | idem | o Inbox não registra MCP nos agentes por conta própria |
| `PLANNOTATOR_SHARE=disabled` e `"share": "disabled"` | idem, e `~/.plannotator/config.json` | sem link de compartilhamento: nada sobe para fora da máquina |
| `prompts.inbox.reminder` | `adapters/plannotator/config.json` → `~/.plannotator/config.json` | o agente usa o Inbox só para decisão que trava o trabalho (o texto ainda cita o guia do `/revisao`, que saiu) |
| instruções do guia | `adapters/plannotator/guide-instructions.md` → `~/.plannotator/guide-instructions.md` | valiam para o Guided Review do piloto; o `/revisao` não gera mais guia |

Os dois arquivos de `adapters/plannotator/` são `copy` no `MANIFEST`, porque a tela do plannotator os reescreve.
O `doctor.sh` compara o `config.json` só em `share` e `prompts`; quando diferem, o comando que ele imprime mescla
essas duas chaves e mantém o resto do arquivo. Ele também acusa variável faltando e nota do Inbox em arquivo de
instrução, e avisa quando o Inbox nunca foi ligado.

Duas coisas o plannotator faz sozinho, fora dessas chaves. Ele instala o companheiro no Claude
(`claude plugin install plannotator-run@plannotator`), o que muda `enabledPlugins` no `settings.json` vivo; a
referência já declara o plugin, então o `doctor.sh` não acusa. E ele confere se há versão nova. Para bloquear:
`PLANNOTATOR_SKIP_CLAUDE_PLUGIN_UPDATE=1` (plugins do Claude) e `PLANNOTATOR_UPDATE_CHECK=0` (checagem de versão
e atualização).

## Privacidade

- Tudo fica em `~/.plannotator/`; o Inbox guarda cada projeto em `inbox/projects/`, em arquivos JSONL.
- Ask AI e o Guided Review gerado pela tela rodam pelo `claude` local, na conta em que ele já está logado.
- Um guia exportado como HTML carrega o visualizador de `guides.show`; o conteúdo do guia não sai da máquina.
- Uma vez por dia cada ferramenta do plannotator manda um ping anônimo (nome, versão, semanas de uso).
  `NO_ANON_PING=1` desliga; este repositório deixa o ping como vem, ligado.

## Limites conhecidos

- A tela é em inglês.
- O lembrete e a ferramenta do Inbox só mudam quando o Claude Code reinicia.

## Piloto

Rodou em 2026-12-03, com 10 PRs de um projeto revisados pelo `/revisao` em Guided Review, e fechou no mesmo dia com a
decisão do dono: **evoluir o validator, renomeado para [review](review.md), em vez de adotar o plannotator para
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
os rótulos do capítulo e os valores dos tokens de tema (atribuição em
[`review/LICENSE.plannotator`](../review/LICENSE.plannotator); nenhum código foi copiado, então não houve fork).

Decisões que o piloto deixou:

| Decisão | Situação |
|---|---|
| Aposentar o validator | não: virou o `review` |
| Abrir um fork | não: o review copia layout e interação, sem o código |
| Ligar os outros harnesses ao Inbox | sem efeito: o `review` é um comando, e qualquer harness o roda |
| Desligar o Inbox ou mantê-lo só para decisões | aberta: pergunta feita ao dono na revisão da entrega do `review` |
| Gerar a revisão sozinha ao fim de todo trabalho | aberta |
