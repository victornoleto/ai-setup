# valida — layout aprovado (mockup)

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

## Identidade (a mesma do orq web)
- Base shadcn/ui em cinzas sem matiz, borda de 1 px, quase sem sombra.
- Tokens, tema claro: tinta `oklch(0.145 0 0)`, papel `oklch(1 0 0)`, página `oklch(0.985 0 0)`,
  névoa (hover) `oklch(0.97 0 0)`, selecionado `oklch(0.935 0 0)`, fio `oklch(0.922 0 0)`,
  texto quieto `oklch(0.556 0 0)`, primário `oklch(0.205 0 0)` com texto `oklch(0.985 0 0)`.
  Âmbar só para "espera você": fundo `oklch(0.965 0.06 88)`, texto `oklch(0.34 0.07 70)`.
- Tema escuro (usado no mockup): tinta `0.985`, papel `0.205`, página `0.145`, névoa `0.25`, selecionado `0.30`,
  fio `0.30`, quieto `0.708`, primário `0.922` com texto `0.205`; âmbar com fundo `oklch(0.34 0.06 75)` e
  texto `oklch(0.93 0.08 88)`. Toggle no topo.
- IBM Plex Sans (corpo 1rem/1.65, título 1.45rem/600) e IBM Plex Mono.
- Raios: controle 4px, base 6px, cartão 8px. Botão 36px (pequeno 28px; os principais do painel de resposta 40px).

## Estrutura (inspirada no Plannotator: Annotate + Inbox)
- **Topo (48px):** marca "valida" + caminho da pasta em texto quieto · indicador "Salvo às hh:mm" ·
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
- **Lightbox (E, ou clique na miniatura):** tela cheia, com ←/→ entre as evidências e Esc para fechar.
  O antes × depois alterna entre "Lado a lado" e "Deslizante" (com controle de deslizar).
- **Resumo:** contagens (aprovados, decididos, com mudança, pulados, faltando em âmbar), lista das mudanças
  pedidas, decisões e o aviso "X itens ainda esperam você; voltam na próxima sessão". Botões
  **Enviar respostas Ctrl+Enter** e "Voltar aos itens Esc".
- **Enviado:** "Respostas enviadas. Pode fechar esta aba."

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
- J/→ próximo · K/← anterior · 1–9 escolher opção · E ampliar evidência · R resumo
- Esc fecha o lightbox, sai da caixa de texto ou volta do resumo · Ctrl+Enter envia o pedido de mudança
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
