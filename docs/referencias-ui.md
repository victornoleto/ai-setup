# Referências de UI

Lido por agente antes de criar interface nova. O ponteiro está no `GLOBAL.md`, seção Skills.

## Quando vale

Vale para **o que nasce agora**: produto novo, tela nova sem padrão anterior, redesign pedido.

Projeto que já tem design system, UI kit ou `DESIGN.md` segue o que tem: o kit vence estas
referências, e tela nova é montada com as peças e os tokens dele. Se o kit não cobre o caso, pergunte
antes de trazer algo de fora.

O **piso** (consistência entre telas, proporção, acabamento) vale sempre, com ou sem estas
referências: `~/.claude/rules/ui.md`.

## Direção: precisão calma

Interface rápida, tipografia afiada, hierarquia forte, cor com função, profundidade sutil (hairline,
camadas de superfície), movimento curto e funcional, copy curta, o produto real como protagonista.

**Inspiração, nunca clone.** De cada referência extraia princípio (escala tipográfica, uso do
acento, ritmo, elevação, motion) e crie identidade própria. Logo, paleta exata, fonte proprietária e
layout de uma página específica ficam com o dono.

**Site de marketing ≠ tela de app.** Ferramenta de uso diário (modo Operate da `impeccable`) mostra
ambição em precisão, hierarquia e microinteração. Landing, blog e tela pública de leitura (modo
Read) podem ser mais ousados.

## Fluxo

1. Carregue a skill `impeccable`.
2. Escolha 2 ou 3 referências da tabela e leia o `DESIGN.md` de cada uma:

   ```sh
   gh api repos/VoltAgent/awesome-design-md/contents/design-md/<slug>/DESIGN.md --jq .content | base64 -d
   ```

3. Registre no `DESIGN.md` do projeto, para cada referência, o que se pega e o que se deixa.
4. Tela só está pronta depois do print nas larguras do piso (`playwright-cli`) e de
   `impeccable critique`.

O piso de acessibilidade está no `GLOBAL.md` (cor sempre com segundo canal) e nenhuma referência o
afrouxa: contraste AA, teclado, foco visível, `prefers-reduced-motion`, sem rolagem horizontal.

## Tabela

`slug` é a pasta em `VoltAgent/awesome-design-md`; sem slug, olhe o site.

| Referência | slug | O que pegar |
| --- | --- | --- |
| linear.app | `linear.app` | Escuro quase preto, hairlines, um acento lavanda, tracking negativo nos títulos, print do produto como herói, densidade com respiro |
| vercel.com | `vercel` | Geist sans + mono, preto e branco de alto contraste, grade e linhas finas como estrutura |
| coinbase.com | `coinbase` | Clean e direto: muito branco, um azul, números grandes, frases curtas, fluxo sem atrito |
| stripe.com | `stripe` | Tipografia precisa, gradiente controlado como assinatura, clareza de documentação |
| raycast.com | `raycast` | Profundidade escura, vidro sutil, teclado em primeiro plano, atalhos visíveis |
| resend.com | `resend` | Minimalismo tipográfico, escuro, poucos elementos com muito acabamento |
| cal.com | `cal` | SaaS neutro e amigável, formulário e estado vazio bem acabados; design system aberto (`cosscom/ui`) |
| mercury.com | `mercury` | Fintech calma e refinada: números como tipografia, tons sóbrios |
| wise.com | `wise` | Fintech direta: valor grande primeiro, explicação depois |
| superhuman.com | `superhuman` | Sensação de velocidade, polimento, teclado |
| cursor.com | `cursor` | Ferramenta de desenvolvedor com acabamento de produto de consumo |
| attio.com | — | Tela de app SaaS (tabela, painel lateral, filtro) com acabamento premium |

Ponto de partida por tipo de produto, a justificar ou trocar:

| Produto | Referências |
| --- | --- |
| SaaS de uso diário | Linear (claro) + Cal.com |
| Dado e pesquisa | Vercel + Linear, algarismo tabular na fonte do texto |
| Finanças | Mercury + Coinbase + Wise |
| Blog e leitura longa | blogs da Vercel e da Linear |

## Tiques a decidir, não a herdar

Marcas do visual "gerado por IA". Não use nenhuma, a menos que o `DESIGN.md` do projeto diga qual e
por quê (algumas são assinatura de Linear e Vercel). Apareceu um tique novo em duas telas: acrescente
aqui, com nome concreto.

- Fundo creme ou off-white.
- Uma palavra do título destacada com itálico, negrito ou cor.
- Seção numerada `01 / 02 / 03`.
- Fonte mono em rótulo, metadado ou número. Mono é só para código.
- Botão em formato de pílula.
- Rótulo em CAIXA ALTA.
- Metadado unido por ponto médio (`A · B · C`) e rótulo no formato `PALAVRA — fragmento`.
- `→` pendurado no texto de link ou botão.
- Quase-preto tingido (`#0B0B0B`, `#111`) no lugar de preto; um raio só para tudo; a mesma sombra
  cinza sob cada card.
