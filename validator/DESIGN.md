# validator — layout aprovado (mockup)

Canvas com o mockup: https://claude.ai/artifact/Q2qCSjYPwM2H1uhLfAo8x4
(privado da conta do Victor; vale o **layout A**, com o quadro principal e os quadros de estado `E_*`.
O layout B no mesmo canvas foi descartado.)
O código do quadro principal está ao lado deste arquivo: `mockup-A.dc.html`. Use-o só como referência
visual e de comportamento; ele está no formato de componentes do canvas, não em Svelte.

## Restrições do usuário (duras)
- Daltônico: nenhum estado é indicado só por cor. Sempre palavra + ícone + fundo mais claro ou mais escuro.
  Nunca vermelho contra verde.
- TDAH: cada item precisa ser lido em 1–3 min. O mais importante vem primeiro, com pouco texto por bloco.
- Interface em pt-BR. Funciona em 390 px sem rolagem horizontal. A página não rola: cada painel rola por dentro.

## Identidade (a do plannotator)
Desde 2026-11-27 o validator segue o visual do plannotator (tema `plannotator` em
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
- Lista: item atual é um cartão arredondado com fundo "selecionado", recuado 6px (o "Contents" do plannotator);
  grupos são rótulos, não faixas. Navegação Anterior/Próximo num grupo em pílula, como a toolbar do plannotator.

Referências (docs/referencias-ui.md): do plannotator, a base inteira (paleta, tipo, densidade, painéis);
do Linear, hairline e tracking negativo no título, sem o escuro quase preto como padrão; do Raycast, os atalhos
visíveis (`kbd`) em cada ação, sem o vidro. Daltonismo: o lavanda nunca é o único sinal; selos seguem com ícone e palavra.

## Estrutura (inspirada no Plannotator: Annotate + Inbox)
- **Topo (48px):** marca "validator" + caminho da pasta em texto quieto · indicador "Salvo às hh:mm" ·
  botão de tema · "Resumo R" · botão primário **Enviar respostas**, que abre o resumo.
- **Três painéis colados, separados por bordas de 1 px (sem cartões soltos):**
  1. **Esquerda (288px, fundo página):** progresso ("N de M respondidos", selo âmbar "X faltando", barra
     segmentada por claridade e textura, legenda em palavras). Embaixo, a lista: cada grupo tem uma faixa
     cinza com o nome e "3 de 4"; cada item ocupa duas linhas, a de cima com "nº · Validar/Decidir" e
     o selo de estado, a de baixo com o título em até 2 linhas. O item atual fica com fundo "selecionado".
  2. **Centro (papel):** contexto do grupo · "Item 3 de 9 · Validar" + selo · título · contexto (markdown curto)
     · botão "Abrir ao vivo" (link localhost) · aviso se o item foi pulado · cartão de pergunta (decidir) ·
     evidências (grade de miniaturas; antes × depois lado a lado; log/diff em bloco mono com rolagem própria)
     · "O agente conferiu" (com ícone de check) e "Não verificou" (borda tracejada).
     Barra de baixo: "Anterior K", "Próximo J", atalhos discretos e o aviso "Teclado ativo".
  3. **Direita (340px) "Sua resposta", sempre visível:**
     - validar: **Aprovar A** (primário) · "ou peça uma mudança" · campo "O que quero que mude" sempre aberto
       (M foca o campo) · "Pedir mudança Ctrl+Enter" (só ativo quando há texto) · "Pular por agora P".
     - decidir: caixa "Sua escolha" + "Recomendada: 1. …" · campo de comentário ou outra resposta ·
       primário **Aceitar a recomendada A**, que vira **Confirmar** quando há escolha ou texto · Pular.
     - Embaixo: "Nesta sessão", com as respostas dadas (selo, título, nota). Clicar leva ao item.
- **Em 390 px:** a lista vira o botão "Item 3 de 9", que abre por cima. O painel de resposta vira uma faixa fixa
  embaixo: campo de mudança com 2 linhas + [Aprovar] [Pedir mudança] [Pular]. Para decidir:
  [Aceitar a recomendada/Confirmar] [Pular], com o comentário logo abaixo das opções.
- **Galeria (E, ou clique na miniatura):** Fancybox (`@fancyapps/ui` 6, licença Fancyapps, uso pessoal) num
  `<dialog>` não modal, dentro de um palco que cobre lista + centro abaixo do topo. O painel "Sua resposta" fica
  visível e editável para escrever o feedback olhando a evidência (em 390 px a galeria para acima da faixa).
  Imagem com zoom, vídeo nativo; antes × depois e log/diff são slides HTML com os componentes do validator
  (o antes × depois alterna "Lado a lado" e "Deslizante"). O teclado é do App: ←/→ trocam a evidência,
  os demais atalhos seguem valendo, responder ou trocar de item fecha a galeria, Esc no campo só tira o foco.
- **Resumo:** contagens (aprovados, decididos, com mudança, pulados, faltando em âmbar), lista das mudanças
  pedidas, decisões e o aviso "X itens ainda esperam você; voltam na próxima sessão". Botões
  **Enviar respostas Ctrl+Enter** e "Voltar aos itens Esc".
- **Enviado:** "Respostas enviadas. Pode fechar esta aba."

## Anotação (2026-11-30, molde: plannotator)
- **Barra flutuante** sobre a seleção: cartão `--float-shadow`, botões fantasma "Comentar C", "Riscar D" e rótulos
  rápidos em texto quieto. No diff, a barra fica à direita da linha, para não cobrir os números do Shift+clique.
- **Popover** de comentário: trecho citado (barra lavanda à esquerda), campo de 3 linhas, "Cancelar Esc" e
  "Comentar Ctrl+Enter" (primário).
- **Trecho anotado** (CSS Custom Highlight): comentário = sublinhado lavanda de 2px + fundo `--pri-soft`;
  riscar = tachado na cor da tinta + fundo `--mist`; o pendente fica com o sublinhado tracejado; passar o mouse
  sobre o cartão escurece o fundo.
- **Diff**: tabela com nº antigo e nº novo num só botão, sinal `+`/`−` em negrito, linha removida tachada.
  Linha selecionada ou anotada tem barra de 3px à esquerda + fundo lavanda, e a marca em pílula traz ícone + número.
- **Região na imagem**: retângulo com borda lavanda e anel claro (lê sobre qualquer imagem), com o número numa
  pílula no canto. A região sendo desenhada é tracejada.
- **Cartões** no painel "Sua resposta", abaixo das ações: nº em pílula, ícone + onde ("Contexto",
  "stats.diff · x.html:13–14") e, à direita, os ícones Editar (lápis) e Remover (lixeira), com nome acessível.
  Abaixo: trecho (3 linhas no máximo; sans para prosa, mono só para diff e log; tachado se for riscar) e o texto.
  Passar o mouse sobre o cartão inteiro o deixa com anel de 2px e escurece o trecho no item.
- **Tela estreita:** barra e popover ficam presos embaixo, acima da faixa de resposta, para não cobrir a
  seleção nem as linhas do diff. Os cartões aparecem no fim do item; a faixa mostra "N anotações neste item · Ver".

## Estados (selo = ícone + palavra)
| Estado | Visual |
|---|---|
| Espera você | fundo âmbar + relógio (a única cor com matiz) |
| Aprovado | fundo primário (escuro) + check |
| Mudança pedida | papel + borda cheia na cor da tinta + lápis |
| Pulado | borda tracejada quieta + ícone de pular |
| Decidido | fundo "selecionado" + caixa com check |

## Teclado
O teclado fica ativo quando o foco está na tela; o rodapé mostra se está ativo ou não.
Os atalhos são ignorados enquanto o cursor está numa caixa de texto.
- A aprovar / aceitar a recomendada / confirmar · M focar o campo de mudança ou comentário · P pular
- J/→ próximo · K/← anterior (com a galeria aberta, ←/→ trocam a evidência) · 1–9 escolher opção · E ampliar evidência · R resumo
- Esc sai da caixa de texto, fecha a galeria ou volta do resumo · Ctrl+Enter envia o pedido de mudança
  (na caixa de texto) ou as respostas (no resumo)
- Depois de responder, a tela vai para o próximo item pendente. Sem pendentes, abre o resumo.
  Toda resposta é salva na hora e atualiza o indicador "Salvo".

## Modelo de dados usado no mockup (referência, não contrato)
```
grupo   { id: "B-110", name, ctx }
item    { id, g: grupoId, t: "v"|"d", title, ctx (markdown curto), link?,
          ev?: [{ k: "img"|"ba"|"log"|"diff", label, dark?, text? }],
          ok?: [string], no?: [string],                 # conferiu / não verificou
          opts?: [{ t, d?, rec? }] }                    # só em "d"
resposta { s: "aprovado"|"mudanca"|"pulado"|"decidido", note?, choice? }
```
