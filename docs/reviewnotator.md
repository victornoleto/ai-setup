# reviewnotator

A página local em que você lê, anota e decide uma entrega (`/revisao`) ou um texto que pede o seu julgamento
(skill `review`). É um fork podado do [plannotator](plannotator.md), em `/var/www/victor/produtos/reviewnotator`,
com código e contrato em inglês e a interface em inglês ou pt-BR (Configurações › Geral › Language).

- **Comando:** `reviewnotator <pasta>` abre a página e imprime o `responses.json` quando você envia;
  `reviewnotator check <pasta>` só confere a pasta. O lançador é `bin/reviewnotator`.
- **Formato e contrato:** `docs/format.md` no repositório do reviewnotator.
- **Na página:** uma decisão para a entrega inteira; cada commit tem o botão "Marcar como lido", que não aprova;
  decisões em blocos `:::question`; imagens lado a lado e galeria com comentário por região.
- **Saiu do review v1 (2026-12-04):** `:::log`, `:::video`, o comparador deslizante de antes e depois e a aprovação
  por seção.
