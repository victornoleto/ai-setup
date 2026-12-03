# validator

> **Congelado desde 2026-12-03.** A revisão de entrega passou a ser pilotada no [plannotator](plannotator.md), e
> o destino do validator se decide ao fim do piloto. Até lá, `/validator` só entra por comando e segue funcionando.

GUI local (127.0.0.1) para validar o que um agente fez sozinho. O agente monta uma **pasta de sessão** com os itens
e as evidências, roda `validator <pasta>` e fica esperando. Você responde item a item, quase só com teclado, e clica
em **Enviar**. O comando imprime as respostas no stdout e sai.

Spec: [`validator/docs/specs/2026-11-23-valida-design.md`](../validator/docs/specs/2026-11-23-valida-design.md) ·
layout: [`validator/DESIGN.md`](../validator/DESIGN.md) · plano: [`validator/docs/plans/2026-11-23-valida.md`](../validator/docs/plans/2026-11-23-valida.md).

No Claude, `/validator` faz tudo: `/validator` valida o que não foi commitado, `/validator <commit>` um commit,
`/validator a..b` um intervalo e `/validator <texto>` o conceito descrito (skill em `skills/validator/SKILL.md`).

## Uso

```sh
validator <pasta> [--port N] [--no-open]   # abre o navegador e espera o Enviar
validator check <pasta>                    # só confere a pasta; um erro por linha
```

| Situação | stdout | Código |
|---|---|---|
| Enviar | `respostas.json` em uma linha | 0 |
| `check` sem erro | nada | 0 |
| Porta de `--port` ocupada | nada (mensagem em stderr) | 1 |
| Pasta inválida | nada (erros em stderr, `itens[3].evidencias[0].arquivo: não existe`) | 2 |
| `Ctrl-C` / SIGTERM | nada; o que já foi respondido continua salvo | 130 |

A URL vai para o stderr (`validator: http://127.0.0.1:PORTA/`). Sem `--port`, a porta é livre. Duas sessões ao mesmo
tempo usam portas diferentes.

**Para um agente:** rode `validator <pasta>` em background e leia o stdout quando o processo terminar. Cada item com
`estado: "mudanca"` traz em `texto` e/ou `anotacoes` o que mudar; `decidido` traz `opcao` e/ou `texto`; `pulado` e
itens sem chave continuam pendentes (voltam na próxima abertura). Cada anotação tem `alvo` (`contexto`, `agente` ou
`evidencia:N`), `tipo` (`comentario` ou `riscar`), `trecho`, `texto` e, conforme o caso, `linhas`
(`arquivo`, `lado`, `de`, `ate`) ou `regiao` (`x`, `y`, `w`, `h` em fração da imagem). `comentario_geral` vale para a
sessão inteira.

## Pasta de sessão

```
<pasta>/
  validator.json      entrada (o agente escreve)
  evidencias/      arquivos citados; o servidor só serve daqui
  respostas.json   saída (só o validator escreve)
```

Dois tipos de item: **validar** (contexto curto, link "Abrir ao vivo", evidências, "o agente conferiu / não
verificou"; Aprovar, Pedir mudança, Pular) e **decidir** (2 a 9 opções, a recomendada primeiro; Aceitar a
recomendada, Confirmar, Pular). Evidências: `imagem`, `antes_depois`, `log`, `diff` (arquivo ou `texto`) e
`video`. Exemplo completo: [`validator/fixtures/sessao-exemplo/validator.json`](../validator/fixtures/sessao-exemplo/validator.json).
JSON Schema para quem gera: [`validator/schema/sessao.v2.json`](../validator/schema/sessao.v1.json).

## Anotações

Como no plannotator, você comenta no ponto exato, e a anotação grava na hora:

- **Texto** (contexto, "o agente conferiu", log): selecione o trecho e use a barra **Comentar `C`**, **Riscar `D`**
  ou um rótulo rápido ("Está errado", "Por quê?", "Teste isto").
- **Diff**: clique no número de uma linha e use `Shift`+clique para estender no mesmo arquivo. A barra abre à direita.
- **Imagem**: na galeria, **`G`** (ou o botão "Marcar região") e arraste um retângulo.

As anotações aparecem em cartões no painel "Sua resposta". O cartão leva ao trecho e tem as ações editar e
remover. Item sem resposta que recebe uma anotação vira "mudança pedida". **Aprovar** um item com anotações mantém
as anotações como observações. O Resumo tem um **comentário geral** para a entrega inteira.

O destaque usa a CSS Custom Highlight API, então o texto da página não muda. Comentário: sublinhado + fundo.
Riscar: tachado. Linha anotada: barra à esquerda + número.

## Teclado

`A` aprovar / aceitar a recomendada / confirmar · `M` campo de mudança · `P` pular · `J`/`→` próximo ·
`K`/`←` anterior · `1`–`9` opção · `E` ampliar evidência · `R` resumo · `C` comentar / `D` riscar a seleção ·
`G` marcar região (galeria) · `Esc` descarta a seleção / fecha / sai do campo / volta ·
`Ctrl+Enter` pede a mudança (no campo) ou envia (no resumo). Dentro de um campo de texto, só `Esc` e `Ctrl+Enter`
valem; o rodapé diz "Teclado ativo" ou "Teclado pausado".

A evidência ampliada abre numa galeria (Fancybox) que cobre a lista e o centro e deixa o painel "Sua resposta"
à vista e editável: com ela aberta, `←`/`→` trocam a evidência, `M` vai ao campo, `A`/`P`/`Ctrl+Enter` respondem
(e fecham a galeria). `Esc` no campo só tira o foco; fora dele, fecha a galeria.

## Segurança

Só `127.0.0.1`. `Host` precisa ser `127.0.0.1:<porta>` ou `localhost:<porta>`; escrita (`PUT`, `DELETE`, `POST`)
exige `Origin` local e o token que o servidor injeta na página. Evidência só de dentro de `evidencias/` (sem `..`,
sem symlink para fora). CSP sem rede externa; fontes empacotadas. Markdown do contexto passa por `DOMPurify`.
`respostas.json` é escrito de forma atômica.

## Desenvolvimento

```sh
python3 -m unittest discover -s validator/tests -t validator   # da raiz do ai-setup
cd validator/web && npm install
npm test            # vitest: estado e teclado
npm run check       # svelte-check
npm run build       # gera dist/ (versionado) e dist/src.hash; o doctor acusa dist velho
npx playwright test # e2e: teclado, galeria, resumo, envio e 390 px (sobe o validator numa cópia da fixture)
```

`npm run dev` usa o Vite com proxy para um `validator <pasta> --no-open --port 49400` já rodando
(`VALIDATOR_DEV_PORT` muda a porta).
