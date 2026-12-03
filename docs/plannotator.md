# plannotator

[Plannotator](https://github.com/backnotprop/plannotator) é a tela local (127.0.0.1) em que você revisa o que o
agente propõe e o que ele entrega: o plano antes da execução e, desde 2026-12-03, a **entrega** depois dela.
O `/revisao` transforma um commit, uma branch ou um intervalo num guia em capítulos, a **leitura obrigatória**
da entrega: o que mudou, por quê, o que resolve, de quais commits veio e o que só você pode conferir.

Foi adotado em vez de evoluir o [validator](validator.md) porque já trazia pronto o que faltava: capítulos ao
lado do diff, conversa sobre um trecho e histórico por projeto. As alternativas avaliadas estão no
[catálogo](catalogo.md#avaliados-e-adiados).

## O que usamos

| Para quê | Como |
|---|---|
| Revisar o plano antes de executar | automático: o agente sai do modo de plano e a tela abre |
| Ler uma entrega em capítulos | `/revisao [alvo]` manda um **Guided Review**: capítulos por importância (núcleo, efeitos, cola), cada um com o texto ao lado do diff e a marca de lido |
| Ver commit a commit | aba **Commits** do `plannotator review`: o diff e a mensagem de cada um |
| Perguntar sobre um trecho | selecione as linhas e use **Ask AI**: quem responde é a própria sessão do agente, com o contexto dela |
| Pedir ajuste | anote a linha e envie; cada anotação volta ao agente como pedido localizado |
| Ver só o que mudou depois do ajuste | `plannotator review --base <sha que você leu>` |
| Histórico das entregas | **Inbox**: uma conversa por frente de trabalho, agrupada por projeto, com busca entre projetos |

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

O piloto roda só no Claude Code. Codex, OpenCode, Antigravity e Kiro alcançam o Inbox por
`plannotator inbox mcp`; a ligação deles entra pelo `MANIFEST` quando o piloto fechar.

## Uma entrega, do começo ao fim

`/revisao` sem argumento revisa a branch atual contra a base (ou, estando na base, o que não foi commitado).
Aceita também uma branch, um commit, `-N` e `a..b` (skill em `skills/revisao/SKILL.md`).

1. O agente mede o alvo, classifica cada arquivo por risco, procura o que quebra, reúne o porquê de cada commit
   e prova o que consegue sozinho (suíte, prints).
2. O guia chega ao Inbox, na conversa daquela frente de trabalho. O corpo abre com o veredito do agente e traz
   os prints e as decisões que só você toma, como perguntas com opções. A última pergunta é sempre a aprovação.
3. Você lê capítulo a capítulo. Cada um traz sete rótulos: **O que mudou**, **Por quê**, **O que resolve**,
   **Commits**, **Conferir**, **Provado** e **Não verificado**.
4. Você anota, pergunta e responde, e envia. O agente faz um commit por pedido e responde na mesma conversa com
   a lista pedido → commit e o comando da rodada seguinte.
5. Você aprova: responde **Aprovar** à pergunta "Aprova a entrega?". O agente grava uma página `entregas/AAAA-MM-DD-<slug>.md` no ai-memory: alvo,
   intenção, o que mudou, suas decisões e pedidos, pendências e onde ver.

Sem o Inbox, o agente salva o guia (`plannotator guide import`) e abre `plannotator review --base <sha> --gate`.
A tela abre no diff, e o guia fica a dois cliques: o botão **Guide**, no topo à esquerda, e a linha com o título
dele em **Previous guides** (o **Generate guide** da mesma tela gera outro guia com IA). Sem o plannotator, o
agente entrega um roteiro em texto de até 25 linhas.

## O que este repositório governa

Ao ligar, o Inbox conecta os agentes que encontra e escreve uma nota nas instruções de cada um. Esses arquivos
são links para `adapters/` e para o `GLOBAL.md`, então a nota sujaria o repositório e entraria em todo turno.
O lembrete padrão ainda pede ao agente que seja proativo no Inbox, o oposto de uma leitura obrigatória.

| O quê | Onde | Efeito |
|---|---|---|
| `PLANNOTATOR_INBOX_NOTES=0` | `env` do `settings.json` do Claude e `adapters/shell/aliases.sh` | o Inbox não escreve nota nas instruções dos agentes |
| `PLANNOTATOR_INBOX_CONNECT=0` | idem | o Inbox não registra MCP nos agentes por conta própria |
| `PLANNOTATOR_SHARE=disabled` e `"share": "disabled"` | idem, e `~/.plannotator/config.json` | sem link de compartilhamento: nada sobe para fora da máquina |
| `prompts.inbox.reminder` | `adapters/plannotator/config.json` → `~/.plannotator/config.json` | o agente usa o Inbox só para a entrega do `/revisao` e para decisão que trava o trabalho |
| instruções do guia | `adapters/plannotator/guide-instructions.md` → `~/.plannotator/guide-instructions.md` | pt-BR, os sete rótulos, capítulos por importância, identificação por palavra e posição (nunca por cor) |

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

## Capacidades desligadas

`plannotator inbox capability` lista as chaves do Inbox. Duas vêm desligadas e ficam assim até o piloto pedir:
`code_review` (notas por linha no guia que o agente envia; com ela ligada, `chapter_diagrams` pede um desenho
por capítulo) e `board` (quadro do trabalho em andamento). Para ligar uma:
`plannotator inbox capability <nome> on`.

## Limites conhecidos

- A tela é em inglês; o texto dos guias sai em pt-BR.
- Cada arquivo entra em um capítulo só, então "um capítulo por commit" só existe quando nenhum arquivo aparece
  em dois commits. Por isso os capítulos seguem a importância e citam os hashes.
- Review por URL de PR cobre GitHub, GitLab, Bitbucket e Forgejo. Outro remoto (Azure DevOps, por exemplo) entra
  pelo review local, que só precisa do git.
- O lembrete e a ferramenta do Inbox só mudam quando o Claude Code reinicia.

## Fork

O código é aberto (MIT ou Apache-2.0) e o repositório documenta o build do binário. Fork é o último degrau,
porque o upstream anda rápido e o plugin se atualiza por cima. Para cobrir uma lacuna, nesta ordem:

1. configuração (`~/.plannotator/config.json`, variáveis de ambiente);
2. ponto de extensão: instruções do guia, `prompts.*`, temas, External Annotations API;
3. issue ou PR no upstream (`plannotator feedback`);
4. fork com patch pequeno sobre uma tag.

## Piloto

Começou em 2026-12-03 e vai por uma semana, com pelo menos cinco entregas revisadas. Cada lacuna entra aqui com
a classe que a resolve.

| Data | Lacuna | Classe (configuração, upstream ou fork) | Situação |
|---|---|---|---|
| 2026-12-03 | Os seis rótulos do capítulo não têm lugar para o que foi provado; na primeira entrega a prova foi parar em "Não verificado: nada: …" | configuração (`guide-instructions.md`) | resolvida em 2026-12-03: o dono pediu o rótulo **Provado**, entre **Conferir** e **Não verificado** |
| 2026-12-03 | `plannotator guide import` nunca substitui um guia, e a CLI não apaga guia salvo: um guia refeito deixa o anterior na lista | upstream | aberta; contorno: o × ao lado do guia, em **Previous guides** |
| 2026-12-03 | No caminho do guia salvo a tela abre no diff e o guia fica a dois cliques (**Guide** → **Previous guides**), sem link que abra direto nele; o dono viu só os diffs e perguntou pelos relatórios | upstream | aberta; contorno: o agente diz os dois cliques. A conferir: como o guia chega pelo Inbox |
| 2026-12-03 | Ao ligar o Inbox, o binário foi de 0.29.4 para 0.29.17 e o plannotator instalou sozinho o plugin `plannotator-run`, mudando `enabledPlugins` no `settings.json` vivo; `PLANNOTATOR_INBOX_CONNECT=0` não cobre isso, e o `doctor.sh` acusou | configuração | resolvida: o companheiro entrou na referência do `settings.json` |
| 2026-12-03 | Pelo Inbox, responder às perguntas da entrega não aprova nada: na primeira entrega a aprovação só veio quando o agente perguntou, numa segunda mensagem | configuração (skill `revisao`) | resolvida: a primeira mensagem já traz a pergunta "Aprova a entrega?" |

Decisões para o fim do piloto: aposentar o validator; gerar a entrega sozinha ao fim de todo trabalho; abrir um
fork; ligar os outros quatro harnesses.
