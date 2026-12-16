# orq — fila de tarefas para agentes de código

Você tem uma atividade grande (um card, uma spec, um plano) e quer que agentes trabalhem nela por horas
sem você acompanhar cada passo, sem abrir mão de qualidade: plano revisado, verificação automática,
dúvidas decididas por mais de um modelo, e você chamado só quando a decisão é sua. É isso que o orq faz.

## Em uma página

A atividade vira uma **fila de tarefas pequenas**, uma por arquivo. Cada tarefa roda em **sessões novas**,
com papéis separados:

| Papel | O que faz | Padrão (`orq/orq.toml`) |
|---|---|---|
| planejador | lê a tarefa e o repositório, escreve o plano, revisa cada entrega e assume no último ciclo | Claude Opus 5.5, effort high |
| executor | executa o plano e commita | Claude Sonnet 5, effort high |
| revisor | confere em sessão nova o que o planejador assumiu | Claude Opus 5.5 |
| conselho | 3 votantes em paralelo, só leitura: decidem as dúvidas | Claude Opus 5.5 |
| desempatador | decide quando o conselho não tem maioria | Claude Opus 5.5, effort max |
| operador | o chat do painel: lê seu texto livre e propõe comandos | Claude Sonnet 5, effort medium |
| wizard | o `orq new`: monta a fila com você, em sessão interativa | Claude Opus 5.5 |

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

Você acompanha pela **interface web** ou por um **painel** no terminal (o motor roda desanexado: fechar a tela não para a fila) e
recebe no celular, pelo ntfy, só o que precisa de você. **`git push` é bloqueado** em todas as sessões.

**Use quando** o trabalho se divide em tarefas de 20 a 90 min de agente, cada uma com "pronto quando"
e uma verificação. **Não use** para exploração aberta ou para algo que cabe numa sessão só.

## Começar uma fila

```sh
orq new docs/.local/specs/fire-hotspot/2026-09-30-painel   # wizard: monta <pasta>/orq/ com você
orq check docs/.local/specs/fire-hotspot/2026-09-30-painel # confere antes de rodar
orq run docs/.local/specs/fire-hotspot/2026-09-30-painel   # motor em segundo plano + interface web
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
orq new <pasta> [--repo DIR]
orq check <pasta>
orq run <pasta> [--repo DIR] [--account N] [--run-dir DIR] [--next N] [--new] [--headless] [--gui]
orq web [--port N] [--no-open]  # a interface web, uma para todas as execuções, só em 127.0.0.1
orq runs [-n 10]
orq attach [run-dir]
orq resume [run-dir] [--account N] [--retry NN-tarefa]... [--next N] [--headless] [--gui]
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
no mesmo worktree. `--retry` exige o nome exato da tarefa e arquiva seus relatórios antes de recomeçar.

## Painel

![Painel do orq: tarefas com estado, duração, custo e diff à esquerda; timeline embaixo; stream das sessões à direita](img/orq-painel.png)

- O motor roda desanexado: **`q`** (ou `ctrl+q`) fecha o painel e a execução continua; `orq attach` reabre.
- Estado por glifo e texto, sem depender de cor: `✓` ok, `▶` rodando, `⏸` pausada, `·` pendente, `✗` falhou,
  `⊘` pulada.
- **enter** (ou clique) numa tarefa abre o histórico dela: arquivos alterados, o fluxo de ciclos (plano → execução
  → verificação → revisão), onde foi o tempo de cada fase, as pendências e o custo por papel.

  ![Detalhe de uma tarefa: diff por arquivo, fluxo dos ciclos com tempo por fase, pendências e custo](img/orq-detalhe-tarefa.png)

- **enter** num item da timeline abre o detalhe. Numa revisão reprovada, mostra por que voltou: o resumo do
  planejador e uma tabela com severidade, onde, o quê e a correção pedida. Numa decisão, mostra os votos e as
  justificativas, com um botão para trocar a escolha.

  ![Detalhe de uma revisão reprovada: resumo do planejador e tabela de problemas com severidade e correção](img/orq-revisao-reprovada.png)
- Abaixo de 120 colunas, as metades alternam com **`ctrl+t`**. **`esc`** sai do chat, **`i`** volta a ele;
  fora do chat, `p` pausa ou continua e `f` liga ou desliga o seguimento do stream.

### Chat: ajustes ao vivo

| Comando | Efeito |
|---|---|
| `/add <texto> [--after NN]` | cria a tarefa na fila (no fim, ou `NNa-…` logo depois da NN) |
| `/skip NN` · `/unskip NN` | pula ou devolve uma tarefa pendente |
| `/edit NN` | abre a tarefa pendente no `$EDITOR` |
| `/note <texto> [--task NN]` | instrução para o próximo prompt da tarefa em curso (ou da NN) e das seguintes |
| `/answer <id> <nº ou texto>` | responde a pergunta aberta (no painel, basta digitar sem barra) |
| `/decision <qid> <opção ou texto>` | troca uma decisão do conselho; se a tarefa já terminou, cria a tarefa de ajuste |
| `/plan NN <instrução>` | o planejador refaz o rascunho do plano de uma tarefa pendente (só com `[plan] ahead`) |
| `/cost [NN]` | custo estimado por papel (planejador, executor, revisor final, conselho, operador), total e por tarefa |
| `/pause` · `/resume` · `/stop` | pausa ou para no próximo ponto seguro (entre duas chamadas); `orq resume` continua |
| texto sem barra | vai ao **operador** (LLM, só leitura), que responde e propõe comandos; `y` aplica, `n` descarta |

Os mesmos comandos funcionam sem painel: `orq send <run-dir> "/skip 03"`.

Comandos são confirmados individualmente depois de aplicados. A criação de tarefas, notas e trocas de decisão
usam o ID do comando para evitar duplicação na reentrega; respostas à intervenção são persistidas. `/stop`
também interrompe a espera entre tentativas por quota ou erro transitório, antes da próxima chamada.

## Quando a fila precisa de você

Com `[intervene] enabled = true` (padrão), a fila **pausa e pergunta** em vez de falhar ou bloquear:

| Gatilho | Opções | Sem resposta |
|---|---|---|
| Decisão do conselho com 2 ou 2,5 pts | as do conselho; recomendada = a escolhida | depois de `decision_timeout` (1 h), segue com a escolha: **[DECISÃO SEM USUÁRIO]** |
| Tarefa bloqueada (árvore suja, executor travado) ou que falhou (chamada, revisão final, verificação depois do takeover, laço de dúvidas) | 3 ou 4, montadas pelo operador (só leitura), uma recomendada | espera; lembrete no ntfy a cada `reminder` (2 h) |
| Orçamento estourado: `[loop] max_task_time` (tempo ativo da tarefa, 3 h) ou `max_run_cost` (US$ da execução, desligado) | as mesmas; `retry` segue sem perguntar de novo nesta tarefa | espera, como acima |

Cada opção de bloqueio/falha é uma ação: `retry` (refaz a fase com uma nota), `replan` (volta ao plano), `accept`
(fecha como **ok, aceita pelo usuário**), `skip` (pula) ou `stop` (para; `orq resume` volta à mesma pergunta).

A pergunta aparece num bloco destacado acima do chat (`[PRECISA DE VOCÊ]`, a recomendada com `★ RECOMENDADA`); o
celular (ntfy) recebe só a fila e a tarefa. Consulte os detalhes no painel antes de responder com o **número** da
opção (no painel ou no botão da notificação) ou com **texto livre** no
painel: o operador avalia se basta; se não, faz a próxima pergunta. Depois de 3 rodadas, só número.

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

O global fica em [`orq/orq.toml`](../orq/orq.toml). A fila repete só o que muda, em `<pasta>/orq/orq.toml` (modelo em
[`orq/defaults/`](../orq/defaults/)). Precedência: global → fila → variáveis `ORQ_*` → flags.

```toml
[roles.executor]                 # planner, executor, reviewer, voter (count), tiebreak, operator, wizard
harness = "codex"                # claude | codex | opencode | kiro
model = "gpt-5.6-sol"            # opencode: "provedor/modelo", ex. "openrouter/~deepseek/deepseek-v4-flash-latest" · kiro: nome do `kiro-cli chat --list-models`, ex. "claude-opus-5.5"
effort = "high"                  # claude e kiro: low…max · codex: minimal…high · opencode: --variant
sandbox = "home"                 # off (padrão) | home: mesma worktree, sem enxergar ~/.ssh, gh, aws, .netrc, keyring

[verify]
command = "make test"            # vazio = desligado; roda via sh -c na raiz do repo, sem push
timeout = "30m"

[report]
llm_summary = true               # no fim, o planejador (só leitura) escreve "O que foi entregue" no journal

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
3. **Seus ajustes**: na web, **Editar plano** grava o `plan.md` (evento `plan_edit`); a barra de instrução ou
   `/plan NN <instrução>` pede ao planejador para refazer o rascunho. Os dois viram restrição da revalidação.
4. **Revalidação**: quando a tarefa começa, a mesma sessão do planejador confere as premissas contra o que as
   anteriores entregaram de fato e confirma ou atualiza o plano. Se falhar, a tarefa planeja do zero.

Na aba Plano, a tarefa diz `rascunho`, `desatualizado` (a fila mudou depois dele: tarefa criada, pulada, decisão
trocada, tarefa anterior que falhou) ou `revalidado`. Rascunho, refação e revalidação contam como tempo e custo de
plano da própria tarefa. Rascunho que falha não derruba a fila: aquela tarefa e as seguintes planejam na hora.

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
| `NN-tarefa/verify-<ciclo>.log` | a saída completa da verificação automática |
| `NN-tarefa/calls/*` | prompt, stream cru e resposta de cada chamada |

A duração de cada tarefa é a de parede; quando difere, a **ativa** (só chamadas e verificações: sem a espera pelo
usuário nem o tempo com o motor parado) aparece entre parênteses. A lista do painel e a previsão de término usam a
ativa. O journal e o painel mostram a tentativa atual; `events.jsonl` mantém o histórico completo. Depois de `--retry`,
o journal aponta também para o relatório arquivado. Custos incluem tentativas com erro quando o harness informa
o consumo. Sem informação de custo (por exemplo, no adaptador Codex), o total aparece como **parcial**; zero
informado e custo desconhecido são situações distintas. O detalhamento está em `/cost` e nos relatórios finais.

Etiquetas do journal e da timeline: **[PRECISA DE VOCÊ]**, **[INTERVENÇÃO]**, **[DECISÃO SEM USUÁRIO]**, **[VERIFICAÇÃO cN]** (só timeline), **[FALHOU]**, **[BLOQUEIO]**, **[ASSUMIDA PELO PLANEJADOR]**,
**[DECISÃO 2 pts]**/**[DECISÃO 2,5 pts]** (sem unanimidade: vale conferir), **[DECISÃO DO USUÁRIO]**, **[PENDÊNCIAS]**
(só a contagem: o texto de cada pendência e destaque fica na seção da tarefa), **[LIMITE DE USO]**, **[TROCA DE CONTA]**, **[TIMEOUT]**, **[ERRO]**, **[INTERROMPIDO]**, **[PAUSA]**,
**[AJUSTE]**, **[OPERADOR]**, **[ÁRVORE SUJA]**, **[SEM COMMIT]** (terminou ok sem commit: confira).

## Interface web

`orq run` e `orq resume` sobem o motor em segundo plano e abrem o painel no terminal (`orq attach` o reabre);
`--gui` abre a interface web no navegador. `orq web` sobe só o servidor: um para todas as execuções registradas,
em `http://127.0.0.1:49390`, sem login e sem acesso de fora da máquina.

A tela cabe inteira na janela, em cartões que rolam por dentro: a fila, a tarefa selecionada (Plano, Entrega e
como validar, Histórico, Ao vivo), a pergunta que espera você e a atividade, com o que mudou desde a sua última
visita. No topo, o trilho das cinco etapas da tarefa em curso, com harness e modelo. Tema claro e escuro.
Estado nunca depende só de cor: cada item da fila traz a palavra do estado.

Ela lê os mesmos arquivos do run dir que o painel (`orq/src/orq/web/view.py`) e age como o `orq send`: cada
ação vira um comando na caixa de entrada do motor, e a resposta dele aparece na barra de instrução.

| Na tela | Comando |
|---|---|
| botão de uma opção na pergunta que espera você | `/answer` |
| outra opção numa decisão do conselho (aba Plano), com confirmação | `/decision`; em tarefa concluída cria a tarefa de ajuste |
| barra de instrução, com alvo "Tarefa NN" ou "Fila inteira" | `/ask`: o operador responde e propõe comandos; **Aplicar** os envia, **Descartar** fecha |
| Pular, Devolver à fila (tarefa pendente) | `/skip`, `/unskip` |
| Pausar, Retomar, Parar (com confirmação) | `/pause`, `/resume`, `/stop` |
| Editar texto (tarefa pendente) | grava o arquivo da tarefa na fila, como o `/edit` do painel |
| Editar plano (tarefa pendente com rascunho) | grava o `plan.md`; a revalidação respeita a edição |

Com o motor parado, o comando fica guardado e vale no próximo `orq resume`. O servidor só aceita ação com
`Origin` local e um token que a página recebe ao ser servida: outra aba do navegador não comanda os agentes.

A fonte fica em `orq/web/` (Svelte 5 + Vite) e o resultado
compilado em `orq/web/dist/` vai no repositório: quem só usa não precisa de Node. Para alterar a tela:
`cd orq/web && npm install && npm run build`. O `doctor.sh` acusa `dist/` mais velho que a fonte.

## Proteções

- **`git push` travado**: via `GIT_CONFIG_*` no ambiente das sessões, cada remote ganha um `pushurl` inválido e
  toda URL de push é reescrita para um protocolo que não existe (`git push <url>` também falha). O `fetch` segue
  funcionando e o repositório não é alterado. É trava contra o reflexo do agente: quem limpa o ambiente de
  propósito passa, e só o sandbox abaixo segura isso.
- **Sandbox opcional por papel** (`sandbox = "home"`): a sessão roda no mesmo repositório e na mesma worktree,
  mas sem enxergar as credenciais do HOME (`~/.ssh`, `~/.config/gh`, `~/.aws`, `.netrc`, agente SSH, keyring).
  Sem chave, não há push nem leitura de segredo. Custo: `git fetch` de repositório privado e instalação de
  pacote privado deixam de funcionar dentro da sessão. Desligado por padrão.
- Conselho e operador rodam só leitura. Planejador, executor e revisor rodam com as permissões liberadas; o que
  eles podem fazer é o que a tarefa e as regras dizem. Plano ou revisão que mexa no repositório vira
  **[ESCRITA FORA DE HORA]** no journal.
- O run dir é `0700`: streams e logs guardam saída de ferramenta.
- Timeout por chamada (`call_timeout`, 4 h) e orçamento por tarefa e por execução (`[loop] max_task_time`,
  `max_run_cost`): estourou, a fila pergunta em vez de seguir gastando. Erro transitório tem nova tentativa. No limite de uso, espera o reset
  (até `limit_max_wait`, 8 h) ou troca de conta.
- `Ctrl-C`/`kill` no motor registram "interrompido"; `orq resume` continua da fase em curso. IDs de sessão são
  persistidos assim que conhecidos (antes da chamada quando o harness permite escolher o ID). A retomada do
  Codex preserva o acesso somente leitura. O encerramento aguarda até 1 s após TERM e usa KILL no grupo restante.

Retomada de sessão não garante execução exatamente uma vez de ferramentas externas: uma queda entre uma ação
do agente e seu registro ainda exige conferir o estado do repositório. Nenhuma limpeza ou rollback automático
é aplicado aos commits existentes.

## Desenvolvimento

Projeto uv em Python ([`orq/src/orq/`](../orq/src/orq/)); o painel usa Textual. `orq selftest` (ou
`uv run --project ~/.ai-setup/orq pytest`) roda a suíte com o harness **fake**
([`harness/fake.py`](../orq/src/orq/harness/fake.py)): respostas de um JSON por schema, sem gastar quota. O mesmo fake
serve para ver o painel com uma fila de mentira (`harness = "fake"`, `model = "script.json"`).

Para rodar a suíte local isolada, sem rede nem acesso às credenciais (de dentro de `orq/`):

```sh
bash tests/run-isolated.sh -q
```

Esse lançador requer Linux com Bubblewrap e `prlimit`, além da `.venv` já instalada. O checkout fica somente
leitura; arquivos temporários ficam em tmpfs limitado a 256 MiB. A execução tem limites de 110 s de parede,
90 s de CPU, 2 GiB de memória virtual, 128 processos, 32 MiB por arquivo e 256 descritores. Não instala dependências.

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
