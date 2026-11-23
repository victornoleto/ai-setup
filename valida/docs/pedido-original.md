Quero desenhar a interface de uma ferramenta pessoal chamada **valida**. Gere um artifact HTML interativo
(mockup navegável com dados de exemplo; nada de backend) e itere comigo até eu aprovar o layout.

## O que é

Uma GUI local (127.0.0.1) que mostra **o que precisa da minha validação** depois que agentes de IA fizeram o
trabalho sozinhos. Parecida em espírito com o Plannotator (revisão de planos), mas para validar resultados.
Cada item tem: um contexto em texto, o mais sucinto possível; evidências (imagens, vídeo, antes × depois, logs e
diffs); e a minha resposta. Vai ser reutilizada em vários projetos, então o desenho precisa ser genérico.

Stack final (só para você saber os limites; o mockup pode ser HTML puro): Svelte 5 + Vite, servida por um
servidor Python local.

## Sobre mim (restrições duras)

- **Sou daltônico.** Nenhum estado pode ser dito só por cor. Sempre palavra + fundo mais claro/escuro ou ícone.
  Vermelho contra verde nunca separa dois estados.
- **TDAH.** A tela precisa ser lida em 1–3 minutos por item, a informação mais importante primeiro, pouco texto
  por bloco, sem distração.
- Interface em **pt-BR**.

## Dois tipos de item

1. **validar** — título, contexto curto (markdown, ~600 caracteres no máximo), link opcional para abrir a tela
   ao vivo (ex.: `http://localhost:4310/backtest`), evidências, e um bloco "o que o agente já conferiu / o que
   não verificou". Ações: **Aprovar** (a mais comum: precisa de atalho de teclado e ser o botão principal),
   **Pedir mudança** (abre/usa uma caixa de texto "o que quero que mude"), **Pular por agora** (volta na próxima
   sessão).
2. **decidir** — título, contexto, opções numeradas (a recomendada do agente primeiro e marcada como tal em
   palavra), um campo de texto livre e o mesmo "Pular por agora".

Os itens vêm em **grupos** (ex.: "B-110 Redesign", com 1–2 frases de contexto do grupo).

## Fluxo

- Abro a pasta, vejo o progresso (quantos aprovados / com mudança / pulados / faltando) e o primeiro item pendente.
- Respondo item a item, de preferência só com teclado: atalhos para aprovar, ir para "pedir mudança", pular,
  próximo/anterior, escolher opção 1–9 num item "decidir", ampliar evidência. Mostre os atalhos na tela de forma
  discreta.
- Cada resposta é salva na hora (indique "salvo" de forma discreta).
- No fim, um resumo e o botão **Enviar** (devolve as respostas ao agente que está esperando). Depois de enviar,
  a tela diz que pode fechar.
- Evidências: miniatura no item, clique/atalho abre em tamanho real (lightbox), com navegação entre elas; antes ×
  depois lado a lado (ou deslizante); log/diff em bloco mono com rolagem própria.

## Identidade visual (seguir; é a mesma do orq web, outra ferramenta minha)

- Base shadcn/ui em cinzas sem matiz, borda de 1 px, quase nenhuma sombra. Tom neutro, calmo, direto.
- Tokens (claro): tinta de texto `oklch(0.145 0 0)`, papel `oklch(1 0 0)`, página `oklch(0.985 0 0)`, névoa
  (hover) `oklch(0.97 0 0)`, selecionado `oklch(0.935 0 0)`, fio (borda) `oklch(0.922 0 0)`, texto quieto
  `oklch(0.556 0 0)`, primário `oklch(0.205 0 0)` com texto `oklch(0.985 0 0)`. Âmbar só para "espera você":
  fundo `oklch(0.965 0.06 88)`, texto `oklch(0.34 0.07 70)`. Tema escuro com os mesmos papéis (inclua um toggle).
- Fonte IBM Plex Sans (corpo 1rem, line-height 1.65; título 1.45rem/600) e IBM Plex Mono para código.
- Raios: controle 4px, base 6px, cartão 8px. Botão 36px de altura (pequeno 28px).
- Uma tela inteira sem rolagem de página: cartões de altura total que rolam por dentro. Precisa funcionar
  também em 390 px de largura (sem rolagem horizontal).
- A cor é rara de propósito: só o âmbar de "espera você" tem matiz.

## Dados de exemplo para o mockup

Use 3 grupos e ~8 itens: telas de um app de backtest de portfólios (B-110 Redesign, B-107 Calculadoras, B-301
Barômetro de mercado 3×3), com imagens de placeholder (podem ser SVG/gradientes neutros com texto "1440 claro",
"390 escuro"), um item com antes × depois, um com log, e 2 itens "decidir": "Nome do produto" (3 opções) e
"Subir o limite de portfólios por backtest de 5 para 10?" (sim/não/outro). Deixe alguns já respondidos para
mostrar os estados.

Comece propondo 2 layouts diferentes (ex.: lista lateral + detalhe, versus um item por vez em foco), em
seguida o que eu escolher em detalhe.
