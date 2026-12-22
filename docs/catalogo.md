# Catálogo: o que o ai-setup tem e o que não tem

Uma página para responder "o ai-setup tem X?". Como as skills chegam a cada ferramenta está em
[skills.md](skills.md); versão e edições locais das copiadas, em [`skills/UPSTREAM.md`](../skills/UPSTREAM.md).
Skills pessoais ou de empresa ficam no `sync/` de cada um e não aparecem aqui.

**Como uma skill entra no contexto** (coluna "Entra"):

- **roteada:** uma linha da seção "Skills" do `GLOBAL.md` manda carregar (ver [instrucoes.md](instrucoes.md));
- **por descrição:** o modelo carrega quando o pedido bate com a descrição da skill;
- **só por comando:** tem `disable-model-invocation`, então só entra com `/nome`.

## O que tem

### Skills

| Skill | Origem | Para quê | Entra |
|---|---|---|---|
| `orq-setup` | nossa | monta a fila do [orq](orq.md) para uma atividade; é a sessão que o `orq new` abre | por descrição |
| `roteiro` | nossa | `/roteiro <assunto e fontes>`: documento-base para gravar vídeo (o `roteiro.md` que aparece na tela, descritivo e neutro, e o bastidor de quem grava), conferido contra código e prints (`bin/roteiro-verifica` nos trechos) | só por comando |
| `review` | nossa | uma leitura que pede o julgamento do dono e não é uma entrega de código (proposta, comparação, desenho, relatório com evidências): monta a pasta, abre a página do [reviewnotator](reviewnotator.md) e aplica as respostas | por descrição |
| `revisao` | nossa | `/revisao [branch\|commit\|-N\|a..b]`: a leitura obrigatória de uma entrega. Classifica por risco, reúne o porquê de cada commit, prova o que dá e abre a página do [reviewnotator](reviewnotator.md), com uma seção por commit; aplica a resposta do dono rodada a rodada e registra a entrega aprovada no ai-memory | por descrição |
| `handoff` | nossa | o handoff mais detalhado da sessão, impresso, copiado para o clipboard e salvo em `local/handoffs/`, para colar numa sessão nova quando o contexto passar de ~50% | só por comando |
| `instrucoes` | nossa | `/instrucoes <projeto\|global>`: revisa o que o agente lê num projeto (mede, pesquisa, audita, aplica, prova com tarefa real e registra). Para rodar a cada modelo novo; começa por revisar a si mesma ([instrucoes.md](instrucoes.md#revisar-a-cada-modelo-novo)) | só por comando |
| `spec-review` | nossa | `/spec-review <ponto>`: confere o diff contra a issue, o plano ou o card que o pediu; complementa o `/code-review`, que caça bug | só por comando |
| `brainstorming` | [superpowers](https://github.com/obra/superpowers) | desenho aprovado antes de feature ou mudança não trivial | roteada |
| `systematic-debugging` | superpowers | causa raiz antes de corrigir bug ou teste falhando | roteada |
| `writing-plans` | superpowers | plano em passos, depois do desenho aprovado | roteada |
| `test-driven-development` | superpowers | teste falhando antes da implementação | roteada |
| `verification-before-completion` | superpowers | prova rodada antes de dizer "pronto" ou "passando" | por descrição; os modelos Claude atuais já fazem isso, então vale desligar no Claude (`skillOverrides`) |
| `receiving-code-review` | superpowers | avaliar o review antes de aplicar, sem concordar por reflexo | roteada |
| `security-audit` | [cloudflare/security-audit-skill](https://github.com/cloudflare/security-audit-skill) | *guidance mode* por padrão; auditoria completa só quando pedida | roteada |
| `impeccable`, `impeccable-claude` | [pbakaus/impeccable](https://github.com/pbakaus/impeccable) | desenho, revisão e polimento de frontend; uma variante por harness (`impeccable` nos agents, `impeccable-claude` no Claude) | por descrição |
| `writing-for-agents` | [mattpocock/skills](https://github.com/mattpocock/skills) | escrever skill, `AGENTS.md` e `CLAUDE.md` | por descrição |
| `wizard` | mattpocock/skills | gera um wizard em bash para os passos que só o humano faz (credencial, painel de terceiro, migração) | por descrição |
| `retro` | mattpocock/skills | retrospectiva da sessão | só por comando |
| `grill-me` | mattpocock/skills | `/grill-me` entrevista em rodadas até fechar um plano, sem escrever arquivo (traz o corpo do `grilling`) | só por comando |
| `diagram-design` | [cathrynlavery/diagram-design](https://github.com/cathrynlavery/diagram-design) | diagramas de arquitetura, fluxo, sequência, ER e gráficos em HTML/SVG/PNG | por descrição |
| `playwright-cli` | vem dentro da CLI do Playwright | automação de browser pelo shell; acompanha a versão da CLI (ver [skills.md](skills.md)) | por descrição |

### Plugins ligados no Claude

| Plugin | Para quê |
|---|---|
| `commit-commands` | `/commit` e os comandos de commit |
| `plannotator` | revisão do plano numa tela local, antes da execução ([plannotator.md](plannotator.md)). O piloto dele para a entrega fechou em 2026-12-03: a entrega passou para o [reviewnotator](reviewnotator.md), um fork podado dele |
| `plannotator-run` | companheiro do `plannotator`: um hook que encaminha a chamada ao plugin principal no Claude Code 2.1.326 ou mais novo. O próprio plannotator o instala |

### Regras absorvidas no `GLOBAL.md`

Não são skills: viraram linhas do `GLOBAL.md`, que carrega em todo turno. O seu fica no `sync/`;
[instrucoes.md](instrucoes.md) mostra a divisão.

| De | Virou |
|---|---|
| [ponytail](https://github.com/DietrichGebert/ponytail) | a "escada do mínimo" da seção Código: precisa existir? a stdlib faz? a plataforma já tem? uma dependência instalada resolve? Só então escreva |
| [i-have-adhd](https://github.com/ayghri/i-have-adhd) | as regras de resposta para TDAH, em versão compacta |

## O que não tem

### Plugins do Claude que saíram

Os plugins ligados estão em [Plugins ligados no Claude](#plugins-ligados-no-claude). O `doctor.sh` acusa se algum
destes voltar a ligar.

| Plugin | No lugar |
|---|---|
| superpowers | as seis skills copiadas, roteadas pelo `GLOBAL.md` em ~300 B (o plugin injetava ~3 KB em toda sessão) |
| frontend-design | `impeccable`. Reavaliado em 2026-11: as duas disparam no mesmo gatilho, e só a `impeccable` tem PRODUCT.md/DESIGN.md, `critique` e `document`. Os seis tiques visuais que só ele lista vão no DESIGN.md de cada projeto |
| code-review | `/code-review`, nativo do Claude Code |
| code-simplifier | `/simplify`, nativo do Claude Code |
| claude-md-management | regra no `GLOBAL.md`, fato no ai-memory |
| security-guidance | `security-audit`, que vale nas cinco ferramentas (o plugin só existia no Claude) |
| playwright (MCP) | `playwright-cli` pelo shell: o MCP despeja cada snapshot no contexto |
| ponytail | a escada do mínimo, no `GLOBAL.md` |

### Skills que ficaram no pacote de origem

Copiamos só o que usamos, com o uso medido antes ([skills.md](skills.md#trocar-plugin-por-skill)).

**superpowers** (6.4.2: 15 skills, 6 copiadas)

| Skill | Por que não |
|---|---|
| using-superpowers | é a injeção do plugin em toda sessão; a seção "Skills" do `GLOBAL.md` faz o papel dela |
| diagnosing-superpowers | diagnostica o próprio plugin; sem plugin, não tem o que diagnosticar |
| writing-skills | `writing-for-agents` cobre |
| requesting-code-review | `/code-review` (nativo) caça bug; `spec-review` confere contra a spec |
| executing-plans, subagent-driven-development, dispatching-parallel-agents | o orq executa plano com revisão e conselho; fora dele, o `GLOBAL.md` limita a 2 subagents em paralelo |
| using-git-worktrees, finishing-a-development-branch | branch, merge e push ficam com você; commit pelo plugin `commit-commands` |

**mattpocock/skills** (40 skills, 4 copiadas). As que se sobrepõem a algo daqui:

| Skill | No lugar |
|---|---|
| handoff, claude-handoff | `handoff` e os handoffs do ai-memory |
| code-review | `/code-review` (nativo) e `spec-review` |
| tdd | `test-driven-development` |
| diagnosing-bugs | `systematic-debugging` |
| grilling | o corpo dela entrou no `grill-me` |

O resto é fluxo que não usamos aqui: [lista no repositório](https://github.com/mattpocock/skills/tree/main/skills).

**impeccable, cloudflare/security-audit-skill e diagram-design** têm uma skill cada, e ela está aqui. Do
impeccable ficou de fora o plugin, que põe hook em toda edição e só existe no Claude; o detector liga por projeto
com `/impeccable hooks on`.

### Avaliados e adiados

| O quê | Por que não, e quando reabrir |
|---|---|
| [AG-UI](https://github.com/ag-ui-protocol/ag-ui) (protocolo de eventos agente → app, 1.0, avaliado em 2026-11) | é protocolo com SDK, não ferramenta de setup. O painel do orq já lê o `stream-json` dos harnesses direto do run dir, e a integração só cobre Claude (`claude-agent-sdk`) e Antigravity, ficando de fora Codex, OpenCode e Kiro. Reabrir quando surgir um segundo cliente para os mesmos agentes (mobile, Slack, CopilotKit): aí trocar o formato próprio do orq pelo AG-UI se paga |
| [vercel-labs/agent-skills](https://github.com/vercel-labs/agent-skills) `web-design-guidelines` (avaliado em 2026-11) | audita UI contra regras que baixa de uma URL a cada uso (instrução remota); o `impeccable audit` e o ESLint de acessibilidade já cobrem. As demais skills do pacote são de React. Reabrir se um projeto React entrar |
| [ui-ux-pro-max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) (avaliado em 2026-11) | gera um `design-system/MASTER.md` próprio, que concorre com o DESIGN.md da `impeccable`. Reabrir se faltar repertório de paleta ou par tipográfico |
| [Bencium UX Designer](https://github.com/bencium/bencium-claude-code-design-skill) (avaliado em 2026-11) | sem licença declarada e mesma função da `impeccable` |
| [AccessLint](https://github.com/accesslint/claude-marketplace) (avaliado em 2026-11) | plugin + MCP só do Claude. A ideia fica: contraste AA calculado e "cor nunca sozinha" (WCAG 1.4.1) viram teste de token em cada projeto. Reabrir se sair como skill sem MCP |
| Revisão guiada de PR na nuvem: [Linear Diffs](https://linear.app/changelog/2026-05-27-linear-diffs), [Stage](https://hn.svelte.dev/item/47796818), [Devin Review](https://docs.devin.ai/work-with-devin/devin-review), [CodeRabbit Change Stack](https://www.coderabbit.ai/blog/introducing-change-stack-the-first-ai-native-code-review-interface), [Sourcegraph Diff Tour](https://sourcegraph.com/changelog/guided-diff-tour-beta), [Cubic](https://docs.cubic.dev/code-review-platform/intelligent-diff-ordering) (2026-12, só por resumo de busca, sem instalar) | pedem PR hospedado e código na nuvem do fornecedor; a revisão aqui acontece antes do PR, na máquina, com qualquer remoto. O [reviewnotator](reviewnotator.md) faz a leitura em seções localmente. Reabrir se a revisão passar a acontecer no PR |
| Revisores locais de diff: [tuicr](https://github.com/agavra/tuicr), [crit](https://github.com/ekisu/crit), [diffx](https://github.com/wong2/diffx), [linemark](https://github.com/gdaybrice/linemark), [tdiff](https://github.com/owenps/tdiff) (2026-12, só por resumo de busca, sem instalar) | anotam linha a linha e devolvem ao agente, sem seções, sem o porquê e sem evidências; o [reviewnotator](reviewnotator.md) já anota o diff. Reabrir se sobrar só a necessidade de anotar diff no terminal |
| Guias abertos de revisão: [prtour](https://skillsmp.com/creators/2018kguo/prtour), [LaReview](https://github.com/puemos/lareview) (2026-12, só por resumo de busca, sem instalar) | os mais parecidos com o Guided Review do plannotator, cujo piloto fechou em 2026-12-03 a favor do [reviewnotator](reviewnotator.md) (texto na coluna larga, evidências, rodadas). Reabrir se o reviewnotator deixar de ser mantido |
| [Entire](https://github.com/entireio/cli) (2026-12, só por resumo de busca, sem instalar) | liga a transcrição da sessão a cada commit; o ai-memory já guarda a sessão e a página de cada entrega |

## Manter atualizado

Skill nova em `skills/` ganha uma linha em "O que tem"; plugin ligado, uma em "Plugins ligados no Claude"; plugin
removido, uma em "Plugins do Claude que saíram". O `doctor.sh` avisa quando uma pasta de `skills/` não aparece
nesta página.
