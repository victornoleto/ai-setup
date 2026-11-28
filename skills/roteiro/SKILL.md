---
name: roteiro
description: Documento-base para gravar um vídeo de apresentação — o roteiro.md que aparece na tela e o bastidor que só quem grava vê
disable-model-invocation: true
---

## Roteiro

Escreve dois arquivos para a gravação de um vídeo que apresenta um trabalho:

- **`roteiro.md`** é a _vitrine_: fica aberto no preview de Markdown do VS Code e aparece no vídeo.
  Descreve o que foi feito, onde está e por quê, para quem assiste.
- **`roteiro-bastidor.md`** é o _bastidor_: só quem grava vê. Preparo, ordem, tempos, cuidados e
  dúvidas.

Esta skill dá o método e a forma. O assunto do vídeo vem em `$ARGUMENTS`: o que foi feito, para quem
é o vídeo, as fontes (pasta de spec, branch, commit, intervalo, arquivos) e, se houver, a duração.
Instrução sem fonte que se possa ler: pergunte uma vez, numa frase.

O roteiro complementa a evidência da spec (relatório, prints, journal). Ele aponta para ela e resume;
o detalhe fica onde já está.

---

## Passo 1 — Resolver as fontes

Liste o que a instrução aponta e o que existe ao redor:

- Pasta de spec: leia todos os `.md` dela e das subpastas que a instrução citar. Prints em
  `evidence/` (ou equivalente).
- Alvo do Git: `git log --oneline <base>..<head>` e `git diff --stat`. Base padrão: `develop`, senão
  `master`, senão `main`.
- `.ai/README.md` ou `AGENTS.md` do projeto, para nome de telas, menus e convenções.

Pronto quando cada fonte da instrução foi lida inteira e as datas e fases vêm das fontes, não da
memória.

## Passo 2 — Conferir

- **Rota e caminho de menu** de cada tela citada, no código do projeto (arquivo de rotas, config de
  menu, tradução pt-BR dos rótulos). O rótulo do roteiro é o que a tela mostra.
- **Cada print** que o roteiro vai citar: abra e veja. Print que não mostra o que a legenda diz não
  entra.
- **Cada afirmação de entrega** contra o código ou o histórico. A spec é intenção; o código é a
  verdade.

O que não confere vira pergunta no bastidor. Pronto quando toda tela, todo print e toda entrega do
roteiro tem a sua conferência.

## Passo 3 — Escrever a vitrine

Destino: a pasta de spec citada na instrução. Sem spec, `docs/.local/roteiros/AAAA-MM-DD-<slug>/`
(slug em minúsculas, com hífen, do tema ou da branch sem prefixo). Confira com
`git check-ignore -q <pasta>`; sem saída, avise em uma linha.

Siga o modelo da vitrine e as regras de escrita abaixo.

## Passo 4 — Escrever o bastidor

Mesma pasta. Siga o modelo do bastidor.

## Passo 5 — Verificar

```bash
grep -inE "^\s*([-*|]|[0-9]+\.)?\s*(mostrar|mostre|clicar|clique|abrir|abra|passar|passe|rolar|role|deixar|deixe|aplicar|aplique|selecionar|selecione|digitar|digite|entrar|entre|conferir|confira|vá)\b" roteiro.md
grep -inE "\b(vermelh|verde|azul|amarel|laranj|roxo|rosa|cinza)" roteiro.md
grep -nE "\b[0-9a-f]{7,40}\b|!\[" roteiro.md
```

Cada linha que sair: reescreva no presente descritivo, troque a cor por um segundo sinal (forma,
texto, ícone, posição), tire o hash ou a imagem embutida. A cor fica quando outro sinal identifica a coisa sozinho
("o cabeçalho azul": o cabeçalho já é único) ou quando é rótulo da própria tela. Com trecho de código: `~/.ai-setup/bin/roteiro-verifica roteiro.md` sai com zero.

Pronto quando as três buscas saem vazias (ou só com rótulo da tela) e o verificador passa.

## Passo 6 — Fechar

Resposta curta: o caminho dos dois arquivos, a duração estimada e até 3 pontos que pedem o olho de
quem grava (o que não foi conferido, risco na tela, decisão aberta).

---

## Modelo da vitrine (`roteiro.md`)

```markdown
# <nome do trabalho>

<fonte em uma linha: card, spec ou branch> · <período> · <resumo em números, sem hash>

## Índice

1. O pedido
2. <tema ou fase 1>
3. ...
N. Pendências

## O pedido

- O que foi pedido, em 3 a 6 itens, na linguagem de quem pediu.
- Como o trabalho se dividiu (fases, frentes), uma linha por parte.

> "<citação de quem pediu, quando houver>" — <quem>, <onde e quando>

## <Tema ou fase>

<uma a três frases: o objetivo desta parte>

**O que mudou**
- <descrição da tela no presente: "O menu começa recolhido e lembra quem expandiu.">

**Antes × agora** (quando a mudança é visual)
- Antes: <como era>
- Agora: <como é>

**Decisões**
| Ref. | Decisão | Motivo |
|---|---|---|
| P1 | ... | ... |

**Onde aparece**
| Tela | Menu | Rota |
|---|---|---|
| Usuários | Configurações › Usuários | `/security/users` |

**Evidência**
- [Usuários com o cabeçalho novo, 1920](evidence/e29-casca-usuarios-1920.png)

## Pendências

| O quê | Com quem | O que falta |
|---|---|---|
```

- Seções por **tema ou fase**, na ordem em que o trabalho aconteceu. Um ajuste posterior ao
  fechamento ganha seção própria, com a data.
- Seção sem decisão ou sem print omite o bloco, sem bloco vazio.
- Tabela de grupos (várias telas com o mesmo tipo de mudança) cabe dentro de uma seção: tela, o que
  mudou, onde aparece, evidência.
- Link de print com caminho relativo ao `roteiro.md` e legenda que descreve o que se vê. Imagem
  embutida pesa no preview; o link abre em outra aba.

## Modelo do bastidor (`roteiro-bastidor.md`)

```markdown
# Bastidor — <nome do trabalho>

## Antes de gravar
- [ ] Ambiente no ar (comando do projeto), login, dado real na tela.
- [ ] Dados sensíveis visíveis: <onde aparecem nomes de cliente, pessoa, e-mail>.
- [ ] Tamanhos e temas a mostrar: <janela, zoom, tema escuro, celular>.
- [ ] Ações a evitar na tela: <remover, inativar, salvar...>.

## Abas, na ordem
1. <tela> — <rota> — <estado: filtro, aba, rolagem>

## Ordem e tempo
| # | Seção do roteiro | Tela | Tempo |
|---|---|---|---|
| | **Total** | | **<duração pedida, ou 10–15 min>** |

## Perguntas que as fontes não respondem
1. ...

## Mapa dos prints
| Legenda no roteiro | Arquivo |
|---|---|

## Fontes
- <arquivo ou alvo do Git> — <o que veio dele>
```

O bastidor é o lugar da ordem ao apresentador: "abrir", "clicar" e "deixar a tela em" moram aqui.

---

## Regras de escrita da vitrine

Quem lê é quem assiste. O texto aparece no vídeo enquanto o trabalho é mostrado.

1. **Presente descritivo.** A frase descreve a tela ou o sistema: "O botão Filtros guarda a busca."
   O sujeito é a tela, o componente ou o sistema.
2. **Neutro.** Sem primeira pessoa, sem elogio, sem adjetivo que não carrega fato (robusto,
   intuitivo, moderno, simplesmente).
3. Frase de até 20 palavras. Lista em vez de parágrafo. Um assunto por item.
4. Uma palavra, um sentido, no documento inteiro.
5. **Cor com segundo sinal.** "O círculo vira um check", "o escolhido fica em negrito", "o ponto
   antes do texto". A cor pode acompanhar, nunca ser o único sinal.
6. Termos da tela como a tela os escreve. Termo técnico ganha definição curta na primeira vez.
7. No corpo: rota e caminho de menu, sim. Hash, nome de arquivo de código, nome de componente e
   saída de teste ficam no bastidor.
8. Negrito só em rótulo de bloco e de tabela.
9. Decisão sempre com o motivo, e com a referência (P1, D3) quando a fonte tem.
10. Número com unidade e fonte: "de 3 para 5 camadas à vista", não "muito mais espaço".

## Trecho de código

Entra só quando é a explicação mais curta de algo importante para quem assiste. Até 3 por roteiro,
de 5 a 25 linhas, cada um com a âncora:

~~~
```php title="app/Actions/Foo.php:23-41 @f18f86d"
~~~

- Conteúdo de `git show <sha>:<caminho> | sed -n '23,41p'`, sem reformatar nem cortar com `...`.
- Dois pedaços distantes são dois blocos.
- Antes e depois do bloco, uma frase sobre o que o trecho decide.

## O que fica fora da vitrine

- Diff, lista de arquivos alterados, estatística de linhas, nome de teste, contagem de asserção.
- Fala pronta e instrução ao apresentador (vão para o bastidor, e só a instrução).
- Suposição: o que não conferiu é pergunta no bastidor.

$ARGUMENTS
