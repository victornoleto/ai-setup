# review — layout aprovado (mockup)

Canvas com o mockup: https://claude.ai/artifact/Q2qCSjYPwM2H1uhLfAo8x4
(privado da conta do Victor; vale o **layout A**, com o quadro principal e os quadros de estado `E_*`.
O layout B no mesmo canvas foi descartado.)
O código do quadro principal está ao lado deste arquivo: `mockup-A.dc.html`. Use-o só como referência
visual e de comportamento; ele está no formato de componentes do canvas, não em Svelte.

## Restrições do usuário (duras)
- Daltônico: nenhum estado é indicado só por cor. Sempre palavra + ícone + fundo mais claro ou mais escuro.
  Nunca vermelho contra verde.
- TDAH: cada seção precisa ser lida em 1–3 min. O mais importante vem primeiro, com pouco texto por bloco.
- Interface em pt-BR. Funciona em 390 px sem rolagem horizontal. A página não rola: cada painel rola por dentro.

## Identidade (a do plannotator)
Desde 2026-11-27 o review segue o visual do plannotator (tema `plannotator` em
`~/.claude/plugins/marketplaces/plannotator/packages/ui/themes/plannotator.css`) e deixou de ser igual ao orq web.
Os nomes dos tokens em `web/src/app.css` ficaram os mesmos; mudaram os valores.
- Neutros frios (hue 260, croma 0,005–0,025) e um primário lavanda (hue 280): Aprovar, item escolhido em decidir,
  foco, seleção de texto e cursor. Âmbar continua sendo a única cor de estado ("espera você").
- Claro: página `oklch(0.97 0.005 260)`, papel branco, tinta `oklch(0.18 0.02 260)`, fio `oklch(0.88 0.01 260)`,
  quieto `oklch(0.45 0.02 260)`, primário `oklch(0.5 0.25 280)` com texto branco.
- Escuro: página `oklch(0.15 0.02 260)`, papel `oklch(0.22 0.02 260)`, tinta `oklch(0.9 0.01 260)`,
  fio `oklch(0.32 0.02 260)`, quieto `oklch(0.72 0.02 260)`, primário `oklch(0.55 0.22 280)` com texto branco
  (o lavanda claro do plannotator com texto escuro foi testado e recusado em 2026-11-27).
- Inter Variable (corpo 15px/1.625; título 22px/700, tracking −0,025em) e Geist Mono, por `@fontsource-variable`.
- Raios 6/8/10/14px. Cartões sem borda dura: `--card-shadow` (anel de 1px + sombra curta); `--float-shadow` no hover.
- Sumário: a seção em leitura é um cartão arredondado com fundo "selecionado", recuado 6px (o "Contents" do
  plannotator).

Referências (docs/referencias-ui.md): do plannotator, a base inteira (paleta, tipo, densidade, painéis);
do Linear, hairline e tracking negativo no título, sem o escuro quase preto como padrão; do Raycast, os atalhos
visíveis (`kbd`) em cada ação, sem o vidro. Daltonismo: o lavanda nunca é o único sinal; selos seguem com ícone e palavra.

## Estrutura (2026-12-03: três colunas, molde do plannotator)
O contrato e o comportamento estão em `docs/specs/2026-12-03-review-design.md`; aqui fica o desenho. O mockup acima
é da tela antiga (um item por vez) e vale só pela identidade.
- **Topo (48px):** marca "review" · repositório e alvo em mono quieto · progresso em palavras ("3 de 7 seções
  aprovadas") · "Salvo às hh:mm" · tema · botão primário, que diz **Aprovar entrega** sem pedido aberto nem decisão
  sem resposta e **Enviar anotações** quando há. Os dois abrem o Resumo.
- **Três colunas coladas, separadas por fio de 1px. A página não rola: cada coluna rola por dentro.**
  1. **Sumário (248px, fundo página):** progresso (frase, barra segmentada, legenda em palavras) e a lista de
     seções num `nav`. Cada linha: título em até 2 linhas, selo curto (ícone + palavra) e a contagem de anotações.
     A seção em leitura é um cartão arredondado com fundo "selecionado" e `aria-current`. Os `###` ficam recuados
     sob a seção, só para navegar. No pé: "Teclado ativo" ou "Teclado pausado" e os atalhos de navegação.
  2. **Leitura (o que sobra, fundo página):** um cartão de papel de até 1040px com o documento inteiro. Título
     22px/700; abaixo, o veredito do agente em texto quieto. Cada `##` abre com fio em cima, título 18px/600, o selo
     e, à direita, **Aprovar seção `A`** (aprovada: "Aprovada · desfazer") e **Comentar a seção**. Parágrafo até
     80ch; diff, tabela, log e evidência na largura do cartão. O cabeçalho da seção fica preso no topo da coluna
     enquanto ela está em leitura: o botão de aprovar segue à mão e fica claro a qual seção o `A` se aplica. O
     documento termina num pé com o progresso e o botão do Resumo, com folga para a última seção chegar ao topo.
  3. **Anotações (320px, fundo página):** "Nesta seção (N)" e depois "Outras seções", agrupadas pelo título da
     seção; no fim, o comentário geral. Vazio: uma frase que ensina os três gestos (trecho, linha, região).
- **Palco:** a galeria e o modal do arquivo abrem num palco que cobre sumário e leitura e deixa as anotações à
  vista e editáveis. Em tela estreita o palco para acima da faixa de anotações.
- **Tela estreita (≤ 720px):** o sumário vira o botão "Seção 3 de 7", que abre por cima; as anotações viram a
  faixa de baixo ("N anotações · Ver"), que abre o painel por cima; barra e popover ficam presos embaixo.
- **Resumo** (cobre a leitura; sumário e anotações seguem à vista): a frase "Vai como: aprovada / com mudanças
  pedidas / pendente" num cartão, com o motivo em uma linha e a marca redonda na gramática dos selos (check no
  primário, lápis com borda de tinta, relógio no âmbar); as contagens em lista de definição com fios; "Aprovar as
  N seções que faltam" só sem pedido aberto; a lista "Pedidos abertos" (um cartão, linhas separadas por fio, cada
  linha leva ao trecho); o comentário geral; e o pé preso embaixo com **Enviar `Ctrl+Enter`** e "Voltar `Esc`".
- **Enviado:** "Enviado" e "Esperando a versão nova." com um ponto que pulsa enquanto a página consulta o
  servidor (parado com `prefers-reduced-motion`), como a rodada foi, e "Se a página não voltar, o comando abre
  outra aba."

## Anotação (2026-11-30, molde: plannotator)
- **Barra flutuante** sobre a seleção: cartão `--float-shadow`, botões fantasma "Comentar C", "Perguntar Q",
  "Riscar D", "Joinha L" e os rótulos rápidos em texto quieto. No diff, a barra fica à direita da linha, para não
  cobrir os números do Shift+clique. Seleção que sai do bloco não abre a barra: aparece o aviso "Selecione dentro
  de um bloco só".
- **Popover** de comentário ou pergunta: trecho citado (barra lavanda à esquerda), campo de 3 linhas,
  "Cancelar Esc" e o primário "Comentar Ctrl+Enter" ou "Perguntar Ctrl+Enter". "Comentar a seção" abre o mesmo
  popover, sem trecho.
- **Trecho anotado** (CSS Custom Highlight), cada tipo com um traço diferente, nunca só o fundo: comentário =
  sublinhado cheio de 2px + fundo `--pri-soft`; pergunta = sublinhado pontilhado de 2px + o mesmo fundo; riscar =
  tachado na cor da tinta + fundo `--mist`; joinha = fundo `--sel` + ícone de joinha na margem esquerda do cartão.
  O pendente tem o sublinhado tracejado; passar o mouse sobre o cartão da anotação escurece o fundo do trecho.
- **Diff**: tabela com nº antigo e nº novo num só botão, sinal `+`/`−` em negrito, linha removida tachada.
  Linha selecionada ou anotada tem barra de 3px à esquerda + fundo lavanda, e a marca em pílula traz ícone + número.
- **Região na imagem**: retângulo com borda lavanda e anel claro (lê sobre qualquer imagem), com o número numa
  pílula no canto. A região sendo desenhada é tracejada.
- **Cartões** no painel "Anotações": nº em pílula, ícone + palavra do tipo (Comentário, Pergunta, Riscar, Joinha)
  e onde aponta ("Texto", "Seção inteira", "stats.diff · x.html:13–14", "Imagem · região"); à direita, Editar
  (lápis) e Remover (lixeira), com nome acessível. Abaixo: o trecho (3 linhas no máximo; sans para prosa, mono
  para diff e log; tachado se for riscar) e a conversa. A mensagem do agente fica recuada, com fundo `--mist`, o
  estado em palavra (Feito, Respondido, Pendente) com ícone e o commit em mono; quando ela é a última, aparece o
  campo "Responder". Passar o mouse sobre o cartão o deixa com anel de 2px e escurece o trecho no documento.
  Anotação solta (o trecho saiu do texto numa rodada nova): etiqueta âmbar com ícone de alerta, "O trecho não
  está mais no texto", logo abaixo do trecho citado.
- **Tela estreita:** barra e popover ficam presos embaixo, acima da faixa de anotações, para não cobrir a
  seleção nem as linhas do diff. A faixa mostra "N anotações · Ver" e abre o painel por cima.

## Estados (selo = ícone + palavra)
| Estado da seção | Visual |
|---|---|
| Espera você | fundo âmbar + relógio (a única cor com matiz) |
| Aprovada | fundo primário (escuro) + check |
| Mudou (o texto mudou desde o seu último envio) | papel + borda cheia na cor da tinta + lápis |
| Nova (entrou nesta rodada) | fundo "selecionado" + borda tracejada + sinal de mais |

A aprovação vence: seção aprovada mostra "Aprovada" mesmo se mudou. Na barra de progresso, aprovada é o trecho
cheio no primário, "mudou" e "nova" são listrados, e o que espera é âmbar.

## Teclado
Ativo com o foco na página e fora de campo de texto; o pé do sumário diz "Teclado ativo" ou "Teclado pausado".
- `J` / `K` seção seguinte / anterior · `A` aprova a seção em leitura e vai à próxima não aprovada (sem nenhuma,
  abre o Resumo) · `R` Resumo
- `C` `Q` `D` `L` comentar, perguntar, riscar, joinha, com seleção · `E` abre a primeira evidência da seção ·
  `G` marca região (galeria) · `←` / `→` trocam a evidência na galeria e o arquivo no modal
- `Esc` cancela o popover, descarta a seleção, sai do campo, fecha modal ou galeria, volta do Resumo, nessa ordem
- `Ctrl+Enter` grava no popover ou no campo; no Resumo, envia
- Toda ação é salva na hora e atualiza o indicador "Salvo". Botão com atalho leva a tecla no nome acessível.

## Modelo de dados usado no mockup (referência, não contrato)
```
grupo   { id: "B-110", name, ctx }
item    { id, g: grupoId, t: "v"|"d", title, ctx (markdown curto), link?,
          ev?: [{ k: "img"|"ba"|"log"|"diff", label, dark?, text? }],
          ok?: [string], no?: [string],                 # conferiu / não verificou
          opts?: [{ t, d?, rec? }] }                    # só em "d"
resposta { s: "aprovado"|"mudanca"|"pulado"|"decidido", note?, choice? }
```
