---
name: validator
description: Valida com o dono o que um agente entregou — o que não foi commitado, um commit, um intervalo ou um conceito descrito em texto. A skill prova sozinha o que dá, monta a sessão (validator.json + evidências), abre `validator <pasta>`, espera o Enviar e aplica as respostas e anotações. Use em /validator [alvo], quando um trabalho autônomo terminar com itens que pedem o olho ou a decisão do dono, ou para montar, abrir ou aplicar uma sessão do validator.
---

# validator — sessão de validação

O `validator` é uma GUI local. O dono lê cada item e responde de três formas: aprova com uma tecla, pede mudança
em texto ou **anota no ponto exato** (trecho do texto, linha do diff, região de imagem, como no plannotator).
Também decide entre opções e clica em **Enviar**. O comando imprime as respostas e sai. Uso, teclado, códigos de saída e segurança:
`~/.ai-setup/docs/validator.md`. Contrato: `~/.ai-setup/validator/schema/sessao.v2.json` e o exemplo
`~/.ai-setup/validator/fixtures/sessao-exemplo/validator.json`.

## 1. Resolver o alvo

`$ARGUMENTS` decide o que se valida:

| Argumento | Alvo | Medir com |
|---|---|---|
| vazio | o que não foi commitado (modificados + untracked) | `git status --porcelain`, `git diff HEAD`, e cada untracked lido inteiro |
| um commit (`git cat-file -e <arg>^{commit}` passa) | aquele commit | `git show --stat <arg>`, `git show <arg>` |
| `a..b`, branch ou `-N` | o intervalo, com a base da skill `revisao` | `git log --oneline`, `git diff --numstat` |
| qualquer outro texto | o conceito que o dono descreveu | ache as fontes (spec, branch, telas, commits recentes que batem com o texto); sem fonte legível, pergunte uma vez, numa frase |

Chamada sem `$ARGUMENTS` depois de um trabalho seu: o alvo é o que você acabou de fazer.

Pronto quando você tem a lista de arquivos e linhas. Alvo vazio ou acima de 60 arquivos: pergunte se o alvo está
certo e pare.

## 2. Provar sozinho

Classifique cada arquivo por risco com a tabela da skill `revisao` (`~/.ai-setup/skills/revisao/SKILL.md`, passo 2)
e leia o diff de todo arquivo **alto** e **médio**. Rode a suíte do projeto quando leva menos de 2 minutos. Tire
prints com `playwright-cli` pelo shell quando há tela. Isso vale também para links do app no ar, nas larguras que importam.

Pronto quando cada arquivo alto e médio tem um veredito seu: provado (como), ou com uma pergunta que só o dono responde.

## 3. Filtrar

Cada item custa a atenção do dono. Entra só o que pede **julgamento**: gosto visual, texto para ler, conferência
contra um dado que só ele tem, uma regra de negócio que o código pode ter entendido errado, ou uma decisão. O que
você provou sozinho (teste, texto na tela, contagem, largura sem rolagem) vai em `agente.conferido` do item a que
pertence.

Pronto quando cada item restante tem uma pergunta que só o dono responde.

## 4. Montar a pasta

Fora do controle de versão: o scratchpad da sessão, ou uma pasta já ignorada pelo git do projeto.

- `validator.json` em `versao: 2`; `grupos` agrupam por entrega (um card, um commit, uma área).
- Item **validar**: `titulo` é a pergunta em 1 linha; `contexto` (até 600 caracteres, markdown) diz o que mudou e o
  que olhar, o mais importante primeiro; `arquivos` lista os caminhos tocados; `link` aponta a tela ao vivo;
  `agente.conferido` e `agente.nao_verificado` honestos (o que ficou sem prova vai no segundo).
- Item **decidir**: 2 a 9 `opcoes`, a sua `recomendada: true` (no máximo uma), `detalhe` com a consequência de cada.
- **Evidências reais**: captura da tela que o item pergunta, `antes_depois` quando algo mudou de aparência, `log`
  curto. Para código, um `diff` unificado **recortado nos hunks que o item pergunta**
  (`git diff -U3 <base> -- <arquivo>` e corte o resto). O dono comenta linha a linha, então diff enxuto é o que ele lê.
  Arquivos em `evidencias/`; a `legenda` diz largura e tema (`1440, claro`) ou o arquivo.
- Pergunta de cor não existe: o dono é daltônico. Pergunte por texto, contagem, claridade, mudou ou não.

Rode `validator check <pasta>` até sair sem erro.

## 5. Abrir e esperar

- Com o dono presente: rode `validator <pasta>` **em background** e diga a ele, em uma linha, que a sessão abriu e
  quantos itens tem. Espere o processo terminar, sem consultar.
- Em fila sem supervisão (orq, cron): deixe a pasta pronta e escreva no registro da tarefa o comando
  `validator <pasta>` para o dono rodar depois.

Saída: código 0 com o JSON de `respostas.json` no stdout; 130 se ele fechou sem enviar (o que respondeu continua
salvo em `<pasta>/respostas.json`).

## 6. Aplicar

Cada resposta tem `estado`, `texto` e, se o dono anotou, `anotacoes[]`. Cada anotação é um **pedido localizado**:
`trecho` citado, `linhas` (`arquivo`, `lado`, `de`–`ate`) ou `regiao` (fração da imagem), e `texto`; `riscar` sem
texto pede para tirar o trecho.

- `aprovado`: marque como validado onde o projeto registra (checklist, roadmap). Anotações num aprovado são
  observações: faça as pequenas, liste as outras no relatório.
- `mudanca`: o `texto` e cada anotação são pedidos do dono. Faça, prove e registre cada um, citando `arquivo:linha`.
- `decidido`: registre a escolha (`opcao` e/ou `texto`) onde o projeto guarda decisões, e siga com ela.
- `pulado` ou sem resposta: pendente; liste no fim, sem reabrir a sessão por conta própria.
- `comentario_geral` (topo do JSON): vale para a entrega inteira; trate como pedido.

Pronto quando cada item e cada anotação está em uma de quatro listas (validado, mudança feita, decisão
registrada, pendente) e o relatório ao dono traz as quatro contagens e o que ficou pendente.
