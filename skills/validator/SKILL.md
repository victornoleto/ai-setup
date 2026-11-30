---
name: validator
description: Leva ao dono o que só ele valida ou decide — monta a pasta de sessão (validator.json + evidências), abre `validator <pasta>`, espera o Enviar e aplica as respostas. Use quando um trabalho autônomo terminar com itens que pedem o olho ou a decisão do usuário, ou quando pedirem para montar, abrir ou aplicar uma sessão do validator.
---

# validator — sessão de validação

O `validator` é uma GUI local: o dono lê cada item, aprova com uma tecla, pede mudança em texto ou escolhe uma
opção, e clica em **Enviar**; o comando imprime as respostas e sai. Uso, códigos de saída e segurança:
`~/.ai-setup/docs/validator.md`. Contrato completo: `~/.ai-setup/validator/schema/sessao.v1.json` e o exemplo
`~/.ai-setup/validator/fixtures/sessao-exemplo/validator.json`.

## 1. Filtrar

Cada item custa a atenção do dono. Entra só o que pede **julgamento**: gosto visual, texto para ler, conferência
contra um dado que só ele tem (um extrato, uma conta real), ou uma decisão. O que você conferiu sozinho (teste,
texto na tela, contagem, largura sem rolagem) não vira item: vai na lista `agente.conferido` do item a que
pertence. Pronto quando cada item restante tem uma pergunta que só o dono responde.

## 2. Montar a pasta

Fora do controle de versão: o scratchpad da sessão, ou uma pasta já ignorada pelo git do projeto.

- `validator.json` em `versao: 1`; `grupos` agrupam por entrega (um card, um item de roadmap).
- Item **validar**: `titulo` é a pergunta em 1 linha; `contexto` (até 600 caracteres, markdown) diz o que mudou e o
  que olhar, o mais importante primeiro; `link` para a tela ao vivo quando o app estiver no ar;
  `agente.conferido` e `agente.nao_verificado` honestos (o que ficou sem prova vai no segundo).
- Item **decidir**: 2 a 9 `opcoes`, a sua `recomendada: true` (no máximo uma), `detalhe` com a consequência de cada.
- **Evidências reais**, nunca ilustração: captura da tela que o item pergunta (`playwright-cli` pelo shell, nas
  larguras que importam), `antes_depois` quando algo mudou de aparência, `log`/`diff` curtos. Arquivos em
  `evidencias/`; a `legenda` diz largura e tema (`1440, claro`).
- Pergunta de cor não existe: o dono é daltônico. Pergunte por texto, contagem, claridade, mudou ou não.

Rode `validator check <pasta>` até sair sem erro.

## 3. Abrir e esperar

- Com o dono presente: rode `validator <pasta>` **em background** e diga a ele, em uma linha, que a sessão abriu e
  quantos itens tem. Espere o processo terminar; não fique consultando.
- Em fila sem supervisão (orq, cron): não abra. Deixe a pasta pronta e escreva no registro da tarefa o comando
  `validator <pasta>` para o dono rodar depois.

Saída: código 0 com o JSON de `respostas.json` no stdout; 130 se ele fechou sem enviar (o que respondeu continua
salvo em `<pasta>/respostas.json`).

## 4. Aplicar

Para cada resposta:

- `aprovado`: nada a fazer, além de marcar o item como validado onde o projeto registra (checklist, roadmap).
- `mudanca`: o `texto` é o pedido; trate como pedido do dono — faça, prove, e registre.
- `decidido`: registre a escolha (`opcao` e/ou `texto`) onde o projeto guarda decisões, e siga com ela.
- `pulado` ou sem resposta: pendente; liste no fim, sem reabrir a sessão por conta própria.

Pronto quando cada item da sessão está em uma de quatro listas — validado, mudança feita, decisão registrada,
pendente — e o relatório final ao dono diz as quatro contagens e o que ficou pendente.
