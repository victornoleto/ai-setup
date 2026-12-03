---
name: revisao
description: Leitura obrigatória de uma entrega (branch, commit, intervalo ou o que não foi commitado) — página no review com o problema, como foi resolvido, uma seção por commit e o que conferir; aplica a resposta do dono rodada a rodada. Use quando pedirem para revisar, validar ou conferir o que a IA escreveu
---

## Revisão

O dono não escreveu o código: ele valida. A saída é a **leitura obrigatória** da entrega: uma página do `review`
que ele lê inteira, anota no trecho exato e aprova seção por seção. Formato da pasta, do `review.md` e das
respostas: `~/.ai-setup/docs/review.md`.

### Entrada

`$ARGUMENTS` decide o alvo. Base: `develop`, senão `master`, senão `main`; `--base=<ref>` troca.

| Argumento | Alvo | `de` → `até` |
|---|---|---|
| vazio | a branch atual contra a base; estando na própria base, o que não foi commitado | `git merge-base <base> HEAD` → `HEAD`, ou `HEAD` → árvore de trabalho |
| uma branch | aquela branch contra a base | `git merge-base <base> <branch>` → `<branch>` |
| um commit | aquele commit | `<commit>^` → `<commit>` |
| `-N` | os N últimos commits | `HEAD~N` → `HEAD` |
| `a..b` | o intervalo | `a` → `b` |

## Passo 1 — Medir

```bash
git log --oneline <de>..<até>
git diff --numstat <de> <até>
```

Para o que não foi commitado: `git status --porcelain` e `git diff --numstat HEAD`, mais cada arquivo novo.

Feito quando você tem `de` e `até` em SHA, os commits, os arquivos e as linhas. Alvo vazio ou acima de 60
arquivos: pergunte se o alvo está certo e pare.

## Passo 2 — Classificar cada arquivo por risco

Leia o diff de todo arquivo alterado e dê a cada um uma classe:

| Classe | Entra aqui |
|---|---|
| **alto** | autenticação, permissão, dinheiro, migration, apagar ou sobrescrever dado, concorrência, entrada externa sem validação, contrato público (rota, schema, evento) |
| **médio** | regra de negócio, consulta, tratamento de erro, configuração de ambiente |
| **baixo** | texto, estilo, renomeação, teste, documentação, arquivo gerado |

Feito quando todo arquivo do `--numstat` tem classe.

## Passo 3 — Procurar o que quebra

Em cada arquivo **alto** e **médio**, procure e anote com `arquivo:linha`:

- comportamento que mudou para quem usa o sistema;
- caminho de erro ou borda sem tratamento (vazio, nulo, duplicado, sem permissão);
- código alterado sem teste que o exercite: confira com `git diff --stat <de> <até> -- '*test*' '*spec*'`
  e lendo o teste, pelo que ele afirma;
- mudança fora do que os commits dizem fazer.

Feito quando cada arquivo alto e médio tem os achados, ou "nada a apontar".

## Passo 4 — Reunir o porquê

Para cada commit, o motivo e a fonte dele. Procure nesta ordem: o que esta sessão já sabe (quando foi ela que
escreveu), a mensagem do commit (`git log --format=%B <de>..<até>`), a spec, o plano ou o card que o commit ou
a conversa citam, e a memória do projeto (ai-memory, pelo assunto e pelos arquivos tocados).

Feito quando cada commit tem um porquê com fonte, ou a marca "porquê não encontrado".

## Passo 5 — Provar sozinho

- Rode a suíte do projeto quando ela leva menos de 2 minutos; acima disso, o comando vai no corpo da entrega.
- Tela alterada: print do "depois" com `playwright-cli`, nas larguras que importam. O "antes" entra quando já
  existe ou sai em menos de 2 minutos; sem ele, a entrega diz que só há o "depois".

Feito quando cada arquivo alto e médio tem um veredito: provado (como) ou não verificado (por quê).

## Passo 6 — Escrever o `review.md` e abrir a página

Sem o comando `review` (`command -v review` falha): entregue o roteiro em texto do fim desta skill e pare aqui.

Monte a pasta de sessão fora do controle de versão (o scratchpad da sessão, ou uma pasta que o git do projeto já
ignora), com `evidencias/` dentro:

```bash
git -c core.quotepath=false diff <de> <até> > <pasta>/evidencias/alvo.diff
```

Para o que não foi commitado: `git diff HEAD` e, somado ao mesmo arquivo, `git diff --no-index /dev/null <arquivo>`
de cada arquivo novo. Os prints do passo 5 vão para `evidencias/`.

O `review.md` é leitura obrigatória: cada linha precisa ser necessária.

- **Front matter:** `repositorio` (caminho absoluto), `alvo` (`<de>..<até>` em nomes legíveis), `patch:
  evidencias/alvo.diff` e `veredito`: `pode aprovar`, `aprovar depois de N conferências` ou `não aprovar: motivo`.
- **`# Título`:** a entrega em uma linha. Logo abaixo, uma linha com N commits, N arquivos, +A −R.
- **`## Resumo`**, sempre a primeira seção: **Problema**, **Como foi resolvido**, **O que conferir**.
- **Uma seção por commit** numa branch ou intervalo, com o título `<hash curto> <assunto>`. Num commit só, ou no
  que não foi commitado, uma seção por mudança, da mais importante para a menos.
- **Em cada seção**, os rótulos em negrito: **O que mudou**, **Por quê** (com a fonte do passo 4), **O que
  resolve**, **Conferir** (o que só o dono confere), **Provado** (como, do passo 5) e **Não verificado** (por quê).
  Os achados do passo 3 entram na seção do commit que os trouxe.
- **Só as principais alterações**, cada uma como link de código: `[login.py:42](auth/login.py:42)`. O dono abre
  o diff pelo link; um bloco ` ```diff ` entra só quando o trecho explica o que o texto não explica.
- **Evidência:** cada print como imagem, com largura e tema na legenda (`Login, 1440, claro`); `:::antes-depois`
  quando há o antes.
- **`## Decisões`**, a última seção, só se houver: um `:::decidir` por decisão que só o dono toma, com a sua
  recomendada.

Rode `review check <pasta>` até sair sem erro. Depois:

- Com o dono presente: rode `review <pasta>` **em background**, diga a ele em uma linha que a página abriu e
  quantas seções tem, e termine o turno. O processo sai quando ele envia.
- Em fila sem supervisão (orq, cron): deixe a pasta pronta e escreva o comando `review <pasta>` no registro da
  tarefa, para ele abrir depois.

Feito quando o `check` saiu limpo e o comando está rodando (ou está no registro da tarefa).

## Passo 7 — Aplicar a resposta

O stdout do comando é o `respostas.json`. Código 130: o dono fechou sem enviar; o que ele respondeu está em
`<pasta>/respostas.json`, e a página fica fechada até ele pedir.

Cada **pedido aberto** é uma anotação de tipo `comentario`, `pergunta` ou `riscar` cuja última mensagem da
`conversa` é do dono. O `trecho`, as `linhas` ou a `regiao` dizem onde.

| O dono mandou | Você faz | `estado` da réplica |
|---|---|---|
| `comentario` | a mudança, a prova e um commit só para ela | `feito`, com `commit` |
| `riscar` | tira o trecho (do texto ou do código) | `feito`, com `commit` se mexeu no código |
| `pergunta` | responde; o código fica como está | `respondido` |
| pedido que você não atende agora | diz por quê | `pendente` |
| `joinha` | nada: é só um sinal do que está bom | sem réplica |

- `decisoes`: registre cada escolha onde o projeto guarda decisões e siga com ela.
- `comentario_geral`: é pedido para a entrega inteira; a resposta vai na abertura do `review.md`.

Depois, na mesma pasta:

1. Escreva `replicas.json`: `rodada` é o `rodada` do JSON recebido, e cada pedido aberto tem a sua réplica, pelo
   `id` da anotação.
2. Reescreva o `review.md` e o patch com o `até` novo. Cada commit novo ganha a sua seção. Seção cujo commit não
   mudou fica com o texto idêntico: é o que mantém a aprovação dela.
3. `review check <pasta>` e `review <pasta>` em background de novo. A página que ficou aberta recarrega sozinha.

Repita a cada envio, até o JSON chegar com `veredito: "aprovada"`.

Feito quando cada pedido aberto tem réplica no `replicas.json` e a página reabriu, ou o veredito é `aprovada`.

## Passo 8 — Registrar

Toda entrega aprovada ganha uma página no ai-memory: é pedido permanente do dono. Quando o JSON chegar com
`veredito: "aprovada"`, grave pela skill `ai-memory-durable-pages` em `entregas/AAAA-MM-DD-<slug>.md`, com
`kind: delivery` e `tier: semantic`.

~~~markdown
# Entrega: <título do review.md>

- **Alvo:** <repositório> · <branch> · `<de>..<até>` · N commits · N rodadas
- **Problema:** <o do Resumo>
- **O que mudou:** 3 a 5 itens
- **Decisões e pedidos do dono:** cada um com o commit que o atendeu
- **Pendências:** o que ficou para depois, ou "nada"
~~~

Feito quando a escrita devolveu o caminho da página.

## Roteiro em texto

Só para o caminho sem o `review`. Na resposta, neste formato, com no máximo 25 linhas:

~~~markdown
**Veredito:** <pode aprovar | aprovar depois de N conferências | não aprovar: motivo> · N commits, N arquivos, +A −R

**Leia nesta ordem** (máx. 5)
1. `caminho:linha` — por que este primeiro, em uma frase

**Mudou de comportamento** (máx. 5)
- o que o usuário passa a ver ou deixa de ver

**Sem teste** (máx. 3)
- `caminho:linha` — o que ficou descoberto

**Teste à mão** (máx. 3)
1. o que fazer e o que deve acontecer

Baixo risco, só passar o olho: N arquivos (<tipos>).
~~~

Seção sem item sai com "nada". Suíte: uma linha, só se falhou ou não rodou. Identifique o risco pela palavra
(alto, médio, baixo). O que passar das 25 linhas vai para `docs/.local/revisoes/AAAA-MM-DD-<slug>.md`, e a
resposta fecha com o caminho.

$ARGUMENTS
