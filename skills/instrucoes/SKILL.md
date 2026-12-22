---
name: instrucoes
description: Revisa as instruções de agente de um projeto, ou do ai-setup inteiro com `global`. Rode quando sair um modelo novo.
argument-hint: <projeto | pasta | global>
disable-model-invocation: true
---

# Revisão das instruções de agente

Régua afinada em: claude-opus-5-6 · Claude Code 2.1.355 · 2026-12-22

Pedido: $ARGUMENTS

A primeira palavra é o projeto (sem ela, pergunte qual); o resto é instrução extra para esta rodada. Revise o que o agente
lê ali: `CLAUDE.md`, `AGENTS.md`, regras, skills, comandos, `PRODUCT.md`, `DESIGN.md` e o documento que um deles cita pelo
nome. O resto de `docs/` fica de fora. `global` é o ai-setup: o que carrega em todo projeto, com hooks, MCP e
`settings.json`.

A meta é a instrução ser **seguida**. A ordem do ganho: ela chega, é verdade, vira trava quando é mecânica e só então é
curta. Encurtar sozinho não muda a obediência ([1.650 sessões](https://arxiv.org/abs/2605.10039)).

## 1. Afine a régua

Compare o carimbo acima com o modelo e a versão do Claude Code em uso. Modelo igual e carimbo com menos de 60 dias: vá ao
passo 2. Senão:

1. `python3 ${CLAUDE_SKILL_DIR}/medir.py --autoteste`. Se um campo do transcript sumiu, o medidor mostra zero onde há
   uso: conserte antes de medir.
2. Releia `memory`, `skills`, `hooks` e `settings` em `https://code.claude.com/docs/en/<página>.md`, e o guia de prompt do
   modelo em uso (índice em `https://platform.claude.com/llms.txt`). Confira contra eles cada linha da seção **Régua**.
3. Rode a skill `claude-api` com `prompt-audit ${CLAUDE_SKILL_DIR}`: este texto também envelhece.
4. Edite esta skill sem commitar e julgue o projeto já com a régua nova. O diff dela entra nas perguntas do passo 5.

Pronto quando cada linha da Régua foi confirmada, corrigida ou retirada, e o carimbo diz o modelo de hoje.

## 2. Meça

Leia `sync/instrucoes/<projeto>.md` do ai-setup: medidas da última rodada, decisões que não se reabrem e pendências.

Rode `python3 ${CLAUDE_SKILL_DIR}/medir.py <projeto> --mensagens <arquivo>` e guarde a saída, que é o "antes". Leia as
mensagens: correção que o dono repetiu é instrução que falta, que não chega ou que ninguém segue. `--conta <regex>` diz
em quantas sessões um comando apareceu, para medir uma regra mecânica; com dois, em quantas o primeiro veio sem o segundo.
`claude -p "/context" < /dev/null`, na pasta do projeto, mostra o que abre uma sessão nova (instruções, skills, MCP) sem
chamar o modelo.

Pronto quando você diz, com número, o que mais pesa na abertura, o que ninguém usou, que instrução de pasta não chegou,
que caminho citado não existe e que correção se repetiu.

## 3. Pesquise

O que mudou desde o carimbo: a doc do modelo e a do Claude Code, estudo com medida e relato da comunidade. Cada achado
leva link, data e o rótulo **medido** ou **opinião**. Se o passo 1 foi pulado, pesquise só a dúvida que o passo 2 abriu.

Pronto quando cada mudança que você quer propor tem evidência: número do passo 2, doc oficial ou medida de fora. Opinião
sozinha vira pergunta.

## 4. Audite

Num subagente, a skill `claude-api` com `prompt-audit <raiz do projeto>`: ela acha texto de modelo antigo, caminho morto e
contradição. Peça de volta só os achados (arquivo, linha, padrão, correção). O guia dela tem 100 KB, e os limites de
leitura e de comando que ele impõe valem só para a auditoria.

Depois passe a Régua em cada arquivo: a auditoria não vê se a instrução chega, se é seguida nem se devia ser trava. Toda
afirmação sobre o produto (rota, valor, cor, comportamento, estado de uma frente) é conferida no código, também nas skills
e no `PRODUCT.md`: é onde o texto envelhece sem ninguém notar.

Pronto quando cada arquivo de instrução tem destino: fica, corrige, encurta, desce para a doc, vira trava ou sai.

## 5. Pergunte

Até 4 decisões, só as que mudam o trabalho e que o código, a doc e o registro não respondem. Cada uma leva a evidência e a
sua recomendação. Mostre por extenso o texto novo do que vale em todo projeto, e o custo da rodada.

Pronto quando as respostas estão escritas, literais, no registro do projeto.

## 6. Aplique

- **Commits:** um por tema, com `git add` de caminho explícito. Projeto de equipe: branch nova, em worktree. Push e PR, só
  a pedido.
- **Quem cita a regra manda:** antes de cortar, renumerar ou mudar uma frase, `git grep` do número e da frase no código e
  nas docs.
- **Nome é conferido no código** (arquivo, classe, comando, limite) antes de entrar no texto novo. Doc e código divergem: a
  doc segue o código.
- **Outra branch viva no mesmo arquivo** (`git log --all --since=30.days -- <arquivo>`): o trecho que ela já corrigiu entra
  letra por letra; o resto vai na mensagem do commit, como o que ela terá de reaplicar.
- **Compare o texto velho com o novo, regra a regra**, relendo o velho inteiro.

Pronto quando nenhuma regra sumiu sem destino e as travas de doc do projeto passam.

## 7. Verifique

- `claude -p "/context"` de novo, em cada conta, contra o "antes": saiu só o que devia? Desligar uma origem de skill, plugin
  ou conector leva junto o que veio dela, até o que a empresa entrega. Desligue pelo nome.
- Tarefa real, com `${CLAUDE_SKILL_DIR}/prova.sh`: o mesmo pedido com as instruções de antes e de depois. Duas tarefas por
  projeto, que dependam das regras mexidas, a cerca de US$ 1 por lado. Leia os dois diffs regra a regra. As sessões da
  prova viram páginas na memória de longo prazo: liste-as e pergunte ao dono se apaga.

Pronto quando toda regra que o "antes" seguiu o "depois" também seguiu. A que se perdeu volta ao texto, e a prova roda de
novo.

## 8. Registre

Em `sync/instrucoes/<projeto>.md`: a linha de medidas, as decisões que não se reabrem (com motivo e data) e as pendências
(com quem destrava). Marque a releitura das medidas para 7 dias depois.

Cada número sai de um comando rodado no estado final, no checkout principal, com o período que o medidor imprime. Total
contado por regex só entra depois de lidas as ocorrências.

Nesta skill entra só a lição que muda a próxima rodada de qualquer projeto. A de um projeto fica no registro dele.

## Régua

**Chega?**

- Na abertura entram o `CLAUDE.md` da pasta e das de cima, o que ele importa e a regra sem `paths`. `AGENTS.md` só é lido
  quando não há `CLAUDE.md`.
- Instrução de subpasta e regra com `paths` entram quando um arquivo dali é lido ou editado, ou aberto por um comando só de
  leitura (`cat`, `sed -n`). Com pipe, heredoc, `sed -i` ou busca, quem entrega é o hook `instrucao-da-pasta.py`.
- Linha com mais de 2.000 caracteres chega cortada pelo Read.
- A lista de skills tem teto de 1% da janela, e o Claude Code corta descrições a começar pelas menos usadas. Cada descrição
  vai até 1.536 caracteres. Do corpo de uma skill, a compactação guarda os primeiros 5.000 tokens.

**É verdade?**

- Arquivo, classe, comando ou limite citado ainda existe, com esse nome.
- Cada regra tem uma fonte, e as outras apontam para ela. Entre duas que se contradizem, o modelo escolhe uma ao acaso.
- O texto fala do sistema de hoje. Troca em massa do nome de um sistema antigo deixa frase que se contradiz ("nunca migre o
  banco X" ao lado de um `make migrate` que migra o X).

**Devia ser trava?**

- Regra mecânica (nome de arquivo, import, formato, chave de tradução) vira teste, lint ou hook que o projeto já roda. No
  texto fica uma linha que cita a trava.
- Seção gerada por ferramenta que pede correção à mão sai na configuração de quem gera.

**Dá para cortar?** Tamanho não é motivo. Estes são:

- o modelo já faz sem pedir, ou um comando óbvio responde;
- história, medida e o que já foi tentado: descem para a doc ao lado, com ponteiro e os mesmos títulos;
- tabela alinhada com espaço: vira lista, para nenhum formatador realinhar;
- tom de pressão, lista de desculpas e raciocínio passo a passo, escritos para modelo antigo: ficam a regra e o motivo;
- aprovação por etapa: fica uma, do desenho inteiro.

**Fica sempre:** o motivo curto ao lado da regra, checagem de segurança, confirmação de ação destrutiva, regra de negócio
que o código não mostra e a palavra de gatilho na descrição de uma skill.

**Tela:** correção visual repetida em mais de um projeto vai para o piso de UI (regra com `paths` em `~/.claude/rules/`). A
de um projeto só, para o `DESIGN.md` dele.
