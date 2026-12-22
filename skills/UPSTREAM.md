# Skills copiadas de fora

Estas skills não se atualizam sozinhas. **Revise a cada 90 dias**: o `doctor.sh` avisa quando
a data abaixo passa disso.

| Skill | Origem | Versão | Copiada em |
|---|---|---|---|
| brainstorming | github.com/obra/superpowers (MIT, `LICENSE.superpowers`) | 6.4.2 (8ca22db) | 2026-10-04 |
| systematic-debugging | idem | 6.4.2 (8ca22db) | 2026-10-04 |
| writing-plans | idem | 6.4.2 (8ca22db) | 2026-10-04 |
| test-driven-development | idem | 6.4.2 (8ca22db) | 2026-10-04 |
| verification-before-completion | idem | 6.4.2 (8ca22db) | 2026-10-04 |
| receiving-code-review | idem | 6.4.2 (8ca22db) | 2026-10-04 |
| impeccable (+ `impeccable-claude`) | github.com/pbakaus/impeccable (Apache-2.0, `LICENSE.impeccable`) | 4.8.2 (3a2a4a3) | 2026-11-12 |
| security-audit | github.com/cloudflare/security-audit-skill (MIT, `LICENSE.cloudflare-security-audit`) | c1c8a8c | 2026-09-20 |
| writing-for-agents | github.com/mattpocock/skills (MIT, `LICENSE.mattpocock`) | 49dd158 | 2026-10-09 |
| wizard | idem | 49dd158 | 2026-10-09 |
| retro | idem | 49dd158 | 2026-10-09 |
| grill-me (+ corpo do `grilling`) | idem | 4ae2317 | 2026-11-09 |
| diagram-design | github.com/cathrynlavery/diagram-design (MIT, `LICENSE.diagram-design`) | 2.6 (cdfdc96) | 2026-10-09 |

copiado-em: 2026-10-09

## Por que cópia e não plugin

O plugin só existe no Claude Code e no Codex, e injeta em toda sessão ~3 KB mandando invocar
skill antes de qualquer resposta. A cópia chega aos quatro harnesses, e quem roteia é a seção
"Skills" do `GLOBAL.md`.

## Edições locais (reaplicar depois de atualizar)

0. **Reescritas para os modelos Claude atuais** (2026-12-22): `brainstorming`, `systematic-debugging`,
   `test-driven-development` e `receiving-code-review`. Ficou o método; saíram o tom de pressão, as tabelas de
   desculpas, os grafos e a aprovação por etapa (o desenho é aprovado uma vez; em modo de plano, o plano é o desenho).
   O diff com o upstream só serve para achar **método** novo: traga a ideia, não o texto.
   `diagram-design/SKILL.md`: descrição encurtada (ela entra em toda sessão).

   `impeccable`: nenhuma. Ela baixa o binário do motor em `~/.impeccable/bin/` no primeiro uso
   (release do GitHub, conferido por `.sha256`). O hook detector é por projeto e só liga com
   `/impeccable hooks on`; não instale o plugin (põe hook em toda edição, só no Claude).

1. `test-driven-development/writing-good-tests.md`: `superpowers:writing-skills` →
   "skill authoring".
2. `writing-plans/SKILL.md`:
   - A menção a `using-git-worktrees` e a worktree sai; o plano vai para onde o projeto guarda planos.
   - O cabeçalho "REQUIRED SUB-SKILL" vira "execute tarefa por tarefa".
   - A seção **Execution Handoff** é trocada por execução nesta mesma sessão (sem
     `subagent-driven-development` nem `executing-plans`, que não foram copiadas).
   - O `plan-document-reviewer-prompt.md` saiu no upstream 6.4.2; não recriar.
3. `security-audit/SKILL.md` (as três levam a marca `(ai-setup)`, para o diff achar):
   - O diretório de saída padrão sai de `~/security-audit-skill/` para
     `<diretório de projetos>/security-audits/` (o das instruções globais), com a proibição de cair direto em `$HOME`.
   - Em **Universal execution safety**, o parágrafo *Local sandbox reality*: sem root por tool
     call, análise só de fonte é o caminho normal, e o resto vira `needs_validation`.
   - Em **Cost budget**, o parágrafo *Local cap*: 2 subagents em paralelo, salvo pedido
     explícito de auditoria completa com o `budget` registrado.
4. `retro/SKILL.md`: cinco trechos marcados `(ai-setup)` trocam o ambiente do Matt pelo nosso:
   onde ficam os logs de sessão, `.ai/README.md` no lugar de `CODING_STANDARDS.md`, `GLOBAL.md` e
   `machine.md` como escopo global, e skills em `~/.ai-setup/skills/` ligadas pelo `MANIFEST`.
   `writing-for-agents` e `wizard`: nenhuma.
5. `grill-me/SKILL.md`: no upstream, `grill-me` só invoca `grilling`; aqui o corpo do
   `productivity/grilling/SKILL.md` foi copiado para dentro do `grill-me` (nome, descrição e
   `disable-model-invocation` do `grill-me`). Três trechos marcados `(ai-setup)`: no máximo 5
   perguntas por rodada; subagent só com 3+ frentes de busca (o agente busca o fato sozinho);
   fecho com as decisões numeradas, uma por linha.

## Como atualizar

```sh
d=$(mktemp -d) && git clone --depth 1 https://github.com/obra/superpowers "$d"
for s in brainstorming systematic-debugging writing-plans test-driven-development \
         verification-before-completion receiving-code-review; do
  diff -ru "$d/skills/$s" ~/.ai-setup/skills/$s
done

c=$(mktemp -d) && git clone --depth 1 https://github.com/cloudflare/security-audit-skill "$c"
diff -ru "$c/skills/security-audit" ~/.ai-setup/skills/security-audit

i=$(mktemp -d) && git clone --depth 1 https://github.com/pbakaus/impeccable "$i"
diff -ru "$i/.agents/skills/impeccable" ~/.ai-setup/skills/impeccable
diff -ru "$i/.claude/skills/impeccable" ~/.ai-setup/skills/impeccable-claude

m=$(mktemp -d) && git clone --depth 1 https://github.com/mattpocock/skills "$m"
diff -ru "$m/skills/productivity/writing-for-agents" ~/.ai-setup/skills/writing-for-agents
diff -ru "$m/skills/engineering/wizard" ~/.ai-setup/skills/wizard
diff -ru "$m/skills/engineering/retro" ~/.ai-setup/skills/retro
diff -u "$m/skills/productivity/grilling/SKILL.md" ~/.ai-setup/skills/grill-me/SKILL.md
diff -ru "$m/skills/productivity/grill-me/agents" ~/.ai-setup/skills/grill-me/agents

g=$(mktemp -d) && git clone --depth 1 https://github.com/cathrynlavery/diagram-design "$g"
diff -ru "$g/skills/diagram-design" ~/.ai-setup/skills/diagram-design
```

1. Leia o diff. O que não estiver na lista de edições locais é novidade do upstream: traga.
2. Reaplique as edições locais e confira com
   `grep -rn 'superpowers:' ~/.ai-setup/skills` (tem que voltar vazio).
3. Atualize a versão e as datas acima, inclusive a linha `copiado-em:`, e faça o commit.
