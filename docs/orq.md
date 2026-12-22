# orq — fila de tarefas para agentes de código

Você tem uma atividade grande (um card, uma spec, um plano) e quer que agentes trabalhem nela por horas
sem você acompanhar cada passo, sem abrir mão de qualidade: plano revisado, verificação automática,
dúvidas decididas por mais de um modelo, e você chamado só quando a decisão é sua. É isso que o orq faz.

## Em uma página

A atividade vira uma **fila de tarefas pequenas**, uma por arquivo. Cada tarefa roda em **sessões novas**,
com papéis separados:

| Papel | O que faz | Padrão (versão e effort em `apps/orq/orq.toml`) |
|---|---|---|
| planejador | lê a tarefa e o repositório, escreve o plano, revisa cada entrega e assume no último ciclo | Claude Opus |
| executor | executa o plano e commita | Claude Sonnet |
| revisor | confere em sessão nova o que o planejador assumiu | Claude Opus |
| conselho | 3 votantes em paralelo, só leitura: decidem as dúvidas | Claude Opus |
| desempatador | decide quando o conselho não tem maioria | Claude Fable |
| operador | a ação "operador" do painel: lê seu texto livre e propõe comandos | Claude Sonnet |
| wizard | o `orq new` e o refinamento do `orq "texto"`: sessão interativa com você | Claude Opus |
| narrador | resume a tarefa para o painel (feito, fazendo agora, falta, precisa de você), só leitura | Claude Haiku |

Cada papel escolhe harness e modelo: **claude**, **codex**, **opencode** (e, por ele, OpenRouter) ou **kiro**.

O ciclo de uma tarefa:

1. O **planejador** escreve o plano; o **executor** executa e commita.
2. Ficou arquivo sem commit: quem executou tem uma chance de arrumar; senão, a tarefa fica **bloqueada**.
3. Com `[verify] command`, o orq roda a verificação. Falhou, a entrega volta ao executor sem revisão.
   Passou, o planejador **revisa** com a saída à mão. Reprovou, o executor corrige, até `max_cycles` (3).
4. Reprovada no último ciclo, o planejador **assume**; a verificação roda de novo e o **revisor** confere.
5. Toda **dúvida** vai ao **conselho**. Unânime = **3 pontos**; maioria = **2**; sem maioria, o
   desempatador decide = **2,5**. Com 2 ou 2,5, a fila pergunta a você (e segue sozinha se você não
   responder em 1 h).
6. Cada sessão recebe o **progresso** da fila: o que já foi feito (resumo e commits), a atual e o que falta.

Você acompanha por um **painel** no terminal (o motor roda desanexado: fechar o painel não para a fila) e
recebe no celular, pelo ntfy, só o que precisa de você. **`git push` é bloqueado** em todas as sessões.

**Fila** (`orq run`) quando o trabalho se divide em tarefas de 20 a 90 min de agente, cada uma com "pronto quando"
e uma verificação. **Demanda única** (`orq "texto"`) quando é uma coisa só e você quer o mesmo processo sem montar
fila. **Não use** para exploração aberta.

## Uma demanda só

```sh
cd ~/projetos/api
orq "trocar o cache de sessão em memória por Redis, com TTL de 30 min"
orq --file demanda.md --no-refine      # texto já pronto: pula o refinamento
```

O ciclo de uma tarefa da fila, para **uma** demanda, com você por perto:

1. **Refinar**: abre uma sessão interativa (papel `wizard`, prompt `prompts/refine.md`) que lê o repositório e
   pergunta uma coisa por vez até não sobrar dúvida. Ela grava a tarefa com **Pronto quando** (critérios de aceite)
   e **Verificar** (o comando, que vira o `[verify] command`: uma linha inteira entre crases ou a primeira linha de um
   bloco de código; outro texto não é executado, e o orq avisa). Ao sair da sessão, a execução começa.
2. **Aprovar o plano**: o planejador escreve o plano e a execução **espera a sua resposta, sem prazo**. Leia na aba
   Tarefa → Plano e responda `1`. Para mudar, edite com `e` ou responda com texto livre (`i`): o planejador refaz o
   rascunho com a sua instrução (o mesmo que `/plan`) e a pergunta volta. Se o rascunho falhar, a execução também
   espera: tentar de novo ou parar. Parar não aprova: o `orq resume` pergunta de novo.
3. **Rodar**: execução, verificação, revisão e conselho, como na fila. Bloqueio e falha perguntam a você.

| | `orq "texto"` | `orq run <pasta>` |
|---|---|---|
| Entrada | uma frase, ou `--file` | pasta com `NN-nome.md` |
| Refinamento | sessão interativa antes de rodar | o `orq new` já fez |
| Plano | você aprova, sem prazo (`[run] mode = "assisted"`) | roda direto; com `[plan] ahead`, aprovação com prazo |
| Onde fica | `~/.local/state/orq/do/<data>-<slug>/orq/` | `<pasta>/orq/` |

É um run dir comum: `orq resume`, `status`, `review`, `attach` e `send` funcionam igual. A fila é N vezes esse
mesmo processo, sem a sua presença.

## Começar uma fila

```sh
orq new docs/.local/specs/fire-hotspot/2026-09-30-painel   # wizard: monta <pasta>/orq/ com você
orq check docs/.local/specs/fire-hotspot/2026-09-30-painel # confere antes de rodar
orq run docs/.local/specs/fire-hotspot/2026-09-30-painel   # motor em segundo plano + painel
```

A `<pasta>` pode ter qualquer origem (card do Notion, spec, anotações). O `orq new` cria `<pasta>/orq/` e abre o
harness do papel `wizard` em sessão **interativa**, com a skill [`orq-setup`](../skills/orq-setup/SKILL.md). Ela
lê a pasta e o repositório, pergunta uma coisa por vez e divide o trabalho em tarefas pequenas.

```
<pasta>/
  notion.md, plan.md, …   # o contexto da atividade
  orq/
    orq.toml              # só o que difere do global
    regras.md             # anexado a todo prompt: branch, proibições, verificação, onde registrar
    01-algo.md            # uma tarefa por arquivo, em ordem de nome, como um prompt de sessão
    02-outra.md
    runs/<data-hora>/     # uma pasta por execução
```

Dividir para conquistar: cada tarefa é uma sessão de 20 a 90 min de agente, autossuficiente ("pronto quando" e
verificação próprios). O `orq check` avisa quando uma tarefa passa de 6.000 caracteres ou não diz quando está
pronta, quando a branch das regras não é a atual do repositório e quando não há `[verify] command`.

## Comandos

```sh
orq "<demanda>" [--file demanda.md] [--no-refine] [--repo DIR] [--account N] [--headless]
orq new <pasta> [--repo DIR]
orq check <pasta>
orq run <pasta> [--repo DIR] [--account N] [--run-dir DIR] [--next N] [--new] [--headless]
orq runs [-n 10]
orq attach [run-dir]            # reabre o painel
orq resume [run-dir] [--account N] [--retry NN-tarefa]... [--next N] [--headless]
orq send [run-dir] "/comando …"
orq status [run-dir]            # tarefas, custo e a pergunta aberta, com o comando que a responde
orq review [run-dir]            # o que conferir em cada tarefa: commits, como validar, pendências, diff
orq decide "Pergunta?" --option a="Rótulo: detalhe" --option b="…" [--context "…"]
orq notify setup | test
orq selftest
```

Toda execução entra num registro fora do repositório (`~/.local/state/orq/runs.jsonl`). `orq runs` lista as
últimas, com estado (rodando · esperando você · parada · terminou), tarefas feitas/total e o run dir. Sem run dir,
`attach`, `status` e `send` usam a execução mais recente que está rodando (ou a última); `resume`, a última.

`orq run` aceita a pasta da atividade (com `orq/` dentro) ou a própria fila. A árvore precisa estar limpa no
começo de cada tarefa; se não estiver, a tarefa fica **bloqueada**. Com `on_fail = "stop"` (padrão), a fila para
na primeira tarefa que falha.

`orq run` de uma fila cuja execução mais recente não terminou (parada, interrompida ou com `--next`) **continua
essa execução**, como o `orq resume`, e avisa qual é; se ela ainda está rodando, recusa e indica o `orq attach`.
Começa do zero só quando a última terminou, com `--new` ou com `--run-dir`. Ao continuar, vale a configuração salva
da execução (o `--repo` é ignorado; `--account` e `--next` valem).

`--next N` (em `run` e `resume`) executa só as próximas N tarefas pendentes e para como o `/stop`: a execução fica
**parada**, sem resumo final, e `orq resume` continua da seguinte, com ou sem `--next`. Conta toda tarefa que o motor
começou ou retomou nesta subida, inclusive a que falhou; se a N-ésima é a última da fila, a execução termina normal.
Com `[plan] ahead`, os rascunhos continuam sendo de todas as pendentes.

Cada execução nova salva a configuração efetiva (incluindo o `--repo`) em `state.json`. O `resume` usa esse
snapshot, mesmo que o TOML ou o ambiente tenham mudado; `--account` continua sendo uma substituição explícita.
Execuções antigas recuperam o repositório do evento inicial e carregam as demais opções da configuração atual.
O motor mantém locks exclusivos da execução e da árvore de trabalho: duas filas não executam simultaneamente
no mesmo worktree. `--retry` exige o nome exato da tarefa e arquiva seus relatórios antes de recomeçar;
no `orq "texto"`, o plano novo também espera a sua aprovação.

## Painel

`orq run`, `orq resume` e `orq "texto"` sobem o motor em segundo plano e abrem o painel; **`q`** fecha o painel e a
execução continua, `orq attach` reabre. Com `--headless` (ou sem terminal), o motor roda em primeiro plano, sem painel.

Duas linhas fixas no topo: a fila, o estado do motor, a tarefa e a fase em curso, o tempo, o custo e a previsão de
término. Com pergunta aberta, uma faixa logo abaixo, com as opções numeradas. O resto mora em abas:

| Aba | O que mostra |
|---|---|
| **Visão** | a tarefa em curso em três colunas: tarefas e etapas (tempo e barra) · o chat do narrador · **Ao vivo**, o que o agente fala, pensa e faz |
| **Tarefa** | seções Resumo · Plano · Decisões · Etapas (tempo por etapa e por ferramenta, custo por papel) · Diff |
| **Stream** | a saída técnica dos harnesses, com os comandos; `a` alterna entre todas as tarefas e só a escolhida |
| **Linha do tempo** | os eventos; `enter` abre o detalhe (numa decisão, `1`–`9` troca a escolha) |
| **Journal** | o `journal.md` da execução |

Na Visão, as três colunas falam da mesma tarefa. A escolha **acompanha a tarefa em curso** até você mexer nela, e `f` volta
a acompanhar. O chat e o Ao vivo seguem o fim; quem rola para cima fica onde está, e o título conta o que chegou
(`↓ 2 novas · f segue`). O **Ao vivo** é em frases ("leu 6 arquivos: …", "rodando os testes · há 42 s") e nunca mostra o
comando cru: para isso, a aba Stream. O pensamento é o resumo que o Claude devolve (`--thinking-display summarized`, só
planejador, executor e revisor) e costuma vir em inglês; se a versão da CLI recusar a opção, a chamada segue sem ele.

O **Resumo** é o `narrative.md` do narrador enquanto a tarefa roda e o `report.md` (entrega e como validar) depois
que ela termina. Plano, decisões, resumo e journal aparecem como markdown renderizado.

Estado sempre por símbolo e palavra, sem depender de cor: `✓` ok, `▶` rodando, `⏸` pausada ou esperando você,
`·` pendente, `✗` falhou, `⊘` pulada.

| Tecla | Ação |
|---|---|
| `tab` · `shift+tab` · `v` `t` `s` `l` `j` | troca de aba |
| `↑` `↓` · `pgup` `pgdn` · `home` `end` | escolhe a tarefa ou o evento; rola o texto |
| `enter` · `esc` | abre a tarefa escolhida ou o detalhe do evento · volta |
| `←` `→` · `[` `]` | painel da Visão ou seção da aba Tarefa · tarefa anterior e próxima |
| `1`–`9` | responde a pergunta aberta |
| `i` | instrução (abaixo) |
| `n` | pede ao narrador uma mensagem agora |
| `e` | abre no `$EDITOR` a tarefa pendente; na seção Plano, o rascunho do plano |
| `p` · `f` | pausa ou continua · volta a seguir a tarefa atual e o fim do texto |
| `m` | liga ou desliga o mouse |
| `?` · `q` | as teclas · fecha o painel |

**Mouse**: a roda rola o que está sob o cursor. O clique escolhe aba, seção, painel, tarefa ou evento; clicar de novo na
mesma tarefa ou evento abre, e clicar em `f segue` volta ao fim do texto. Numa pergunta aberta, o clique só marca a opção: `enter`
responde e `esc` desiste. Com o mouse ligado, o terminal seleciona texto com `shift` + arrastar (na maioria deles); `m` desliga na hora, e
`[ui] mouse = false`, sempre. Dentro do tmux, precisa de `set -g mouse on`.

`[ui] motion = false` (ou `NO_MOTION` no ambiente) tira a animação do indicador "rodando". De 100 a
149 colunas, a Visão empilha o chat e o Ao vivo; abaixo de 100, mostra só tarefas e etapas.

### Instrução: ajustes ao vivo

`i` abre o compositor: **alvo** (a fila inteira ou uma tarefa, `ctrl+t` troca) → **ação** (`tab` troca) → texto →
`enter`. A linha `envia:` mostra o comando exato antes de enviar.

| Ação | Comando | Efeito |
|---|---|---|
| nota | `/note <texto> [--task NN]` | instrução para o próximo prompt da tarefa (ou da fila) e das seguintes |
| operador | `/ask <texto>` | o **operador** (LLM, só leitura) responde e propõe comandos; `y` aplica, `n` descarta; com outra janela aberta, a proposta espera ela fechar |
| nova tarefa | `/add <texto> [--after NN]` | cria a tarefa na fila (no fim, ou `NNa-…` logo depois da NN) |
| refazer plano | `/plan NN <instrução>` | o planejador refaz o rascunho de uma tarefa pendente |
| pular | `/skip NN` (`/unskip NN` devolve) | pula uma tarefa pendente |
| pausar · parar | `/pause` · `/resume` · `/stop` | no próximo ponto seguro (entre duas chamadas); `orq resume` continua |
| resposta (com pergunta aberta) | `/answer <id> <texto>` | responde com texto livre, no lugar das opções |

Outros comandos, que o compositor aceita escritos à mão (texto começando com `/`) e que o `orq send` também envia:
`/decision <qid> <opção ou texto>` troca uma decisão do conselho (se a tarefa já terminou, cria a tarefa de ajuste)
e `/narrate [NN]` pede o resumo ao narrador.

`--task` e `--after` só valem no começo ou no fim do texto: no meio, são parte do que você escreveu.

Os mesmos comandos funcionam sem painel: `orq send <run-dir> "/skip 03"`. Com o motor parado, o comando fica
guardado e vale no próximo `orq resume`.

Comandos são confirmados individualmente depois de aplicados. A criação de tarefas, notas e trocas de decisão
usam o ID do comando para evitar duplicação na reentrega; respostas à intervenção são persistidas. `/stop`
também interrompe a espera entre tentativas por quota ou erro transitório, antes da próxima chamada.

### Narrador

O narrador manda **uma mensagem por fase** que trabalha (plano, execução, verificação, revisão, takeover), com data e hora.
Enquanto a fase roda, a mensagem fica `▶ em andamento, pode mudar` e é reescrita a cada `[narrator] every` (5 min), se
houve atividade nova; quando a fase termina, vira `✓ concluída`. `⏸ interrompida` é a de um motor que caiu. Pergunta de
bloqueio, falha ou conselho dividido também rende mensagem. A mesma chamada atualiza `NN-tarefa/narrative.md`, o resumo da
aba Tarefa: **Feito**, **Fazendo agora**, **Falta**, **Precisa de você**. Roda em segundo plano, só leitura, com um modelo barato: nunca segura a fila, não conta no tempo ativo, e
uma falha dele fica só no `orq.log`. É uma chamada por vez em cada tarefa: as mensagens que esperam saem em seguida, em ordem. O custo entra na conta da tarefa (`narrador`). `[narrator] auto = false`
deixa só o resumo pedido (`n` ou `/narrate NN`).

## Quando a fila precisa de você

Com `[intervene] enabled = true` (padrão), a fila **pausa e pergunta** em vez de falhar ou bloquear:

| Gatilho | Opções | Sem resposta |
|---|---|---|
| Decisão do conselho com 2 ou 2,5 pts | as do conselho; recomendada = a escolhida | depois de `decision_timeout` (1 h), segue com a escolha: **[DECISÃO SEM USUÁRIO]** |
| Tarefa bloqueada (árvore suja, executor travado) ou que falhou (chamada, revisão final, verificação depois do takeover, laço de dúvidas) | 3 ou 4, montadas pelo operador (só leitura), uma recomendada | espera; lembrete no ntfy a cada `reminder` (2 h) |
| Orçamento estourado: `[loop] max_task_time` (tempo ativo da tarefa, 3 h) ou `max_run_cost` (US$ da execução, desligado) | as mesmas; `retry` segue sem perguntar de novo nesta tarefa | espera, como acima |

Cada opção de bloqueio/falha é uma ação: `retry` (refaz a fase com uma nota), `replan` (volta ao plano), `accept`
(fecha como **ok, aceita pelo usuário**), `skip` (pula) ou `stop` (para; `orq resume` volta à mesma pergunta).

A pergunta aparece numa faixa fixa no topo do painel (`! Precisa de você`, a recomendada com `★ recomendada`); o
celular (ntfy) recebe só a fila e a tarefa. Consulte os detalhes no painel antes de responder com o **número** da
opção (tecla `1`–`9` no painel ou o botão da notificação) ou com **texto livre** (`i`): o operador avalia se
basta; se não, faz a próxima pergunta. Depois de 3 rodadas, só número.

### ntfy no celular

1. Instale o app **ntfy** (Play Store ou F-Droid no Android; App Store no iPhone). No PC não há nada para instalar.
2. Rode `orq notify setup`: gera um tópico aleatório em `~/.config/orq/notify.toml` (fora do repositório: o nome do
   tópico funciona como senha), mostra o nome e manda uma notificação de teste.
3. No app: **+ Subscribe to topic**, cole o tópico, servidor `ntfy.sh`. No Android, ligue **Instant delivery** nessa
   assinatura.
4. `orq notify test` manda outra notificação quando quiser conferir.

Os botões de resposta funcionam no Android e no web app (`https://ntfy.sh/app`); no iPhone, o ntfy não mostra
botões — a notificação avisa e você responde pelo painel (ou pelo web app no navegador do celular). O ntfy mostra
no máximo 3 botões: a recomendada e as duas seguintes, identificadas por número. O título leva só a fila e o id da
tarefa; pergunta, rótulos, caminhos e saídas nunca vão ao ntfy: a mensagem é fixa, com o ID da pergunta e os
números das opções. O diagnóstico completo permanece no painel e no aviso local. Sem `notify.toml`, fica só o `notify-send`.

Também notificam: lembrete de pergunta aberta, decisão que seguiu sem você, espera por limite de uso acima de 30 min
e o fim da fila.

## Configuração

O global fica em [`apps/orq/orq.toml`](../apps/orq/orq.toml). A fila repete só o que muda, em `<pasta>/orq/orq.toml` (modelo em
[`apps/orq/defaults/`](../apps/orq/defaults/)). Precedência: global → fila → variáveis `ORQ_*` → flags.

```toml
[roles.executor]                 # planner, executor, reviewer, voter (count), tiebreak, operator, wizard, narrator
harness = "codex"                # claude | codex | opencode | kiro
model = "gpt-5.6-sol"            # opencode: "provedor/modelo", ex. "openrouter/~deepseek/deepseek-v4-flash-latest" · kiro: nome do `kiro-cli chat --list-models`, ex. "claude-opus-5.5"
effort = "high"                  # claude e kiro: low…max · codex: minimal…high · opencode: --variant
sandbox = "home"                 # off (padrão) | home: mesma worktree, sem enxergar ~/.ssh, gh, aws, .netrc, keyring

[verify]
command = "make test"            # vazio = desligado; roda via sh -c na raiz do repo, sem push
timeout = "30m"

[report]
llm_summary = true               # no fim, o planejador (só leitura) escreve "O que foi entregue" no journal

[narrator]
auto = true                      # uma mensagem por fase; false: só com `n` ou /narrate NN
every = "5m"                     # reescreve a mensagem da fase em curso; "0": só no fim da fase

[plan]
ahead = false                    # true: rascunha o plano de todas as tarefas antes da primeira execução
approve_timeout = "30m"          # espera a sua aprovação dos rascunhos; depois começa sozinha. "0" não espera

[intervene]
enabled = true                   # false: falha/bloqueio encerram a tarefa, como antes
decision_timeout = "1h"
reminder = "2h"

[accounts.claude]
default = "1"                    # 1 = ~/.claude (claude) · 2 = ~/.claude2 (claude2); por papel: account = "2"
fallback = ""                    # "1": no limite de uso troca de conta em vez de esperar
```

O `queue.conf` das filas antigas continua sendo lido: `ORQ_ACCOUNT`, `ORQ_RULES_FILE`, `ORQ_<PAPEL>_MODEL` e outras.

| Harness | Chamada | Saída estruturada | Só leitura / tudo liberado |
|---|---|---|---|
| claude | `claude -p --output-format stream-json` | `--json-schema` | `--permission-mode plan` / `--dangerously-skip-permissions` |
| codex | `codex exec --json` | `--output-schema` | `-s read-only` / `--dangerously-bypass-approvals-and-sandbox` |
| opencode | `opencode run --format json` | schema no prompt + validação | `--agent plan` / `--auto` |
| kiro | `kiro-cli chat --no-interactive --output-format stream-json` (prompt no stdin, retomada com `--resume-id`) | schema no prompt + validação | `--trust-tools=` só de leitura / `--trust-all-tools` |

No kiro o gasto vem em créditos, não em US$: aparece no painel e em `calls/NOME.json`, e não entra no `max_run_cost`.

## Planos antecipados

Com `[plan] ahead = true`, você lê e ajusta o plano de cada tarefa antes de a fila executar qualquer coisa.

1. **Rascunho encadeado**: o planejador escreve o `plan.md` de cada tarefa, em ordem. Cada rascunho lê os
   anteriores, assume que serão executados como planejado e abre com uma seção **Premissas**. Dúvida do rascunho
   vai ao conselho (e a você, sem unanimidade) já nessa fase.
2. **Aprovação com prazo**: a fila pergunta "Planos prontos. Começar a execução?" e espera `approve_timeout`. Sem
   resposta, começa sozinha. "Parar a fila" encerra o motor; `orq resume` começa a executar sem perguntar de novo.
3. **Seus ajustes**: no painel, `e` na seção Plano abre o `plan.md` no `$EDITOR` (evento `plan_edit`); a ação
   "refazer plano" (`/plan NN <instrução>`) pede outro rascunho ao planejador. Os dois viram restrição da revalidação.
4. **Revalidação** (no `orq "texto"`, só se algo mudou desde a aprovação: uma tarefa terminou, o texto da tarefa foi
   editado ou uma instrução sua não entrou no plano): quando a tarefa começa, a mesma sessão do planejador confere as premissas contra o que as
   anteriores entregaram de fato e confirma ou atualiza o plano. Se falhar, a tarefa planeja do zero.

Na linha do tempo, o plano aparece como `rascunho`, `rascunho refeito` ou `revalidado`. Rascunho, refação e
revalidação contam como tempo e custo de plano da própria tarefa. Rascunho que falha não derruba a fila: aquela tarefa e as seguintes planejam na hora
(no `orq "texto"`, a execução pergunta se tenta de novo ou para).

## Run dir

| Arquivo | O quê |
|---|---|
| `journal.md` | o resumo da execução, regenerado a cada evento: **"Leia primeiro"** (só o que pede ação sua), "O que foi entregue" (escrito
pelo planejador no fim, só leitura), uma entrada por tarefa com "Como validar" e link para o report, e **"Operação"** no fim (pausas, esperas e erros já superados) |
| `NN-tarefa/report.md` | o relatório da tarefa, na ordem de quem valida: entrega (commits e arquivos alterados), como validar (1 a 3 passos manuais escritos pelo revisor), pendências e destaques; depois o histórico (plano, execuções, verificações, revisões, decisões, custo) |
| `events.jsonl` | a fonte do journal e da timeline |
| `state.json` | fase, ciclo e sessões de cada tarefa (o que o `resume` lê) |
| `stream.log` / `orq.log` | o stream dos harnesses / o log corrido |
| `inbox.jsonl` | os comandos do painel e do `orq send` |
| `NN-tarefa/plan.md`, `decisions.md` | o plano e as decisões |
| `NN-tarefa/narrative.md` | o último resumo do narrador |
| `NN-tarefa/narrator.jsonl` | as mensagens do chat; o último registro de cada `id` vale |
| `NN-tarefa/live.jsonl` | o que o agente falou, pensou e fez (coluna Ao vivo) |
| `NN-tarefa/verify-<ciclo>.log` | a saída completa da verificação automática |
| `NN-tarefa/calls/*` | prompt, stream cru e resposta de cada chamada |

A duração de cada tarefa é a de parede; quando difere, a **ativa** (só chamadas e verificações: sem a espera pelo
usuário nem o tempo com o motor parado) aparece entre parênteses. A lista do painel e a previsão de término usam a
ativa. O journal e o painel mostram a tentativa atual; `events.jsonl` mantém o histórico completo. Depois de `--retry`,
o journal aponta também para o relatório arquivado. Custos incluem tentativas com erro quando o harness informa
o consumo. Sem informação de custo (por exemplo, no adaptador Codex), o total aparece como **parcial**; zero
informado e custo desconhecido são situações distintas. O detalhamento está na seção Etapas da aba Tarefa e nos
relatórios finais.

Etiquetas do journal e da timeline: **[PRECISA DE VOCÊ]**, **[INTERVENÇÃO]**, **[DECISÃO SEM USUÁRIO]**, **[VERIFICAÇÃO cN]** (só timeline), **[FALHOU]**, **[BLOQUEIO]**, **[ASSUMIDA PELO PLANEJADOR]**,
**[DECISÃO 2 pts]**/**[DECISÃO 2,5 pts]** (sem unanimidade: vale conferir), **[DECISÃO DO USUÁRIO]**, **[PENDÊNCIAS]**
(só a contagem: o texto de cada pendência e destaque fica na seção da tarefa), **[LIMITE DE USO]**, **[TROCA DE CONTA]**, **[TIMEOUT]**, **[ERRO]**, **[INTERROMPIDO]**, **[PAUSA]**,
**[AJUSTE]**, **[OPERADOR]**, **[ÁRVORE SUJA]**, **[SEM COMMIT]** (terminou ok sem commit: confira).

## Proteções

- **`git push` travado**: via `GIT_CONFIG_*` no ambiente das sessões, cada remote ganha um `pushurl` inválido e
  toda URL de push é reescrita para um protocolo que não existe (`git push <url>` também falha). O `fetch` segue
  funcionando e o repositório não é alterado. É trava contra o reflexo do agente: quem limpa o ambiente de
  propósito passa, e só o sandbox abaixo segura isso.
- **Sandbox opcional por papel** (`sandbox = "home"`): a sessão roda no mesmo repositório e na mesma worktree,
  mas sem enxergar as credenciais do HOME (`~/.ssh`, `~/.config/gh`, `~/.aws`, `.netrc`, agente SSH, keyring).
  Sem chave, não há push nem leitura de segredo. Custo: `git fetch` de repositório privado e instalação de
  pacote privado deixam de funcionar dentro da sessão. Desligado por padrão.
- Conselho, operador e narrador rodam só leitura, com `GIT_OPTIONAL_LOCKS=0` e `diff.autoRefreshIndex=false` (como o
  diff do painel): o git deles não disputa o `index.lock` com um commit do executor. Planejador, executor e revisor rodam com as permissões liberadas; o que
  eles podem fazer é o que a tarefa e as regras dizem. Plano ou revisão que mexa no repositório vira
  **[ESCRITA FORA DE HORA]** no journal.
- O run dir é `0700`: streams e logs guardam saída de ferramenta.
- Timeout por chamada (`call_timeout`, 4 h) e orçamento por tarefa e por execução (`[loop] max_task_time`,
  `max_run_cost`): estourou, a fila pergunta em vez de seguir gastando. Erro transitório tem nova tentativa. No limite de uso, espera o reset
  (até `limit_max_wait`, 8 h) ou troca de conta.
- `state.json` que existe e não abre como JSON nunca é gravado por cima: o motor (e o `orq resume`) para com erro até
  você restaurar o arquivo. Evento ou estado que não grava (disco cheio, permissão) também para o motor no próximo ponto
  seguro.
- `Ctrl-C`/`kill` no motor registram "interrompido"; `orq resume` continua da fase em curso. IDs de sessão são
  persistidos assim que conhecidos (antes da chamada quando o harness permite escolher o ID). A retomada do
  Codex preserva o acesso somente leitura. O encerramento aguarda até 1 s após TERM e usa KILL no grupo restante.

Retomada de sessão não garante execução exatamente uma vez de ferramentas externas: uma queda entre uma ação
do agente e seu registro ainda exige conferir o estado do repositório. Nenhuma limpeza ou rollback automático
é aplicado aos commits existentes.

## Desenvolvimento

Rust ([`apps/orq/src/`](../apps/orq/src/)): motor em `engine/`, um adaptador por harness em `harness/`, painel em
`tui/` (ratatui). Prompts, schemas e o `orq.toml` global vão embutidos no binário; `ORQ_HOME` aponta para uma pasta
que os sobrescreve. O `bin/orq` executa `apps/orq/target/release/orq`: depois de mexer na fonte,
`sh install.sh` recompila, e o `doctor.sh` acusa binário mais velho que a fonte. Com fila rodando, o `install.sh`
espera: o motor passa ao Claude o caminho do próprio executável, e trocar o binário no meio invalida esse caminho.

`orq selftest` (ou `cargo test` em `apps/orq/`) roda a suíte com o harness **fake**
([`harness/fake.rs`](../apps/orq/src/harness/fake.rs)): respostas de um JSON por schema, sem gastar quota. O mesmo
fake serve para ver o painel com uma fila de mentira (`harness = "fake"`, `model = "script.json"`).

## Uma fila, vários repositórios

`[run] repo`, `rules_file` e `[verify]` continuam sendo os padrões da fila.
Uma tarefa pode sobrescrever somente esses campos pelo ID do arquivo, sem `.md`:

```toml
[tasks."02-monit"]
repo = "../../monit-worktree"
rules_file = "regras-monit.md"

[tasks."02-monit".verify]
command = "make test"
timeout = "20m"
```

Caminhos relativos são resolvidos a partir da pasta da fila. Planner, executor, revisores,
conselho, intervenção, checks e coleta de commits usam o repositório da tarefa. O snapshot
salvo mantém os overrides no `orq resume`; editar o TOML depois não muda a execução existente.
O motor bloqueia todas as worktrees configuradas e mantém o bloqueio de push nos seus remotes.
Scripts recebem `ORQ_TASK_ID`, `ORQ_TASK_REPO`, `ORQ_QUEUE_DIR` e `ORQ_RUN_DIR`.
`orq check` valida arquivos, regras e repositórios das tarefas. Inicie com `orq run <atividade>`.
