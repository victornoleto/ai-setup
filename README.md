# ai-setup

As instruções que valem em toda sessão de agente, e a fiação que as leva a cada ferramenta. Cinco ferramentas
usam isto: **Claude Code**, **Codex**, **OpenCode**, **Antigravity CLI** (`agy`) e **Kiro CLI**.

A ideia: **cada coisa tem um dono só**, e um script diz quando algo saiu do lugar. Regra vai para instrução,
história vai para memória ([ai-memory](https://github.com/akitaonrails/ai-memory)).

## O que tem aqui

| Funcionalidade | Doc |
|---|---|
| **orq**: fila de tarefas sem supervisão. Opus planeja e revisa, Sonnet executa, as dúvidas vão a um conselho, e você só é chamado quando precisa | [docs/orq.md](docs/orq.md) |
| **Instruções**: um `GLOBAL.md` e um `machine.md` que chegam às cinco ferramentas pelo mecanismo nativo de cada uma, e o `/instrucoes <projeto>`, que as mede e revisa a cada modelo novo | [docs/instrucoes.md](docs/instrucoes.md) |
| **ai-memory**: memória de longo prazo compartilhada entre as ferramentas, e as escolhas para ele conviver com este repositório | [docs/ai-memory.md](docs/ai-memory.md) |
| **sync/**: seus arquivos pessoais e de empresa num repositório privado, sobrepostos a este na instalação | [docs/sync.md](docs/sync.md) |
| **Claude Code**: duas contas logadas ao mesmo tempo, aliases (`claude2`, `xclaude`…) e teto de RAM | [docs/claude-code.md](docs/claude-code.md) |
| **Antigravity CLI** (`agy`): qual modelo Gemini para qual tarefa, cota e modo de permissão (`auto`, `xagy`) | [docs/antigravity.md](docs/antigravity.md) |
| **Skills**: comportamento numa fonte só, em vez de plugin | [docs/skills.md](docs/skills.md) |
| **Catálogo**: o que o ai-setup tem e o que não tem (skills, regras absorvidas, plugins que saíram e skills que ficaram no pacote de origem) | [docs/catalogo.md](docs/catalogo.md) |
| **Referências de UI**: a direção visual e os produtos de referência (Linear, Vercel, Coinbase…) para interface nova, e quando o kit do projeto vence | [docs/referencias-ui.md](docs/referencias-ui.md) |
| **Segurança**: GitHub pelo `gh`, permissões, credenciais negadas, sandbox do Codex | [docs/seguranca.md](docs/seguranca.md) |
| **claude-bridge**: o LLM do ai-memory pela assinatura do Claude Code (`claude -p`), no lugar de uma chave paga | [docs/claude-bridge.md](docs/claude-bridge.md) |
| **reviewnotator**: a leitura obrigatória de uma entrega. O `/revisao` vira uma página em três colunas (sumário, texto, anotações), com o problema, os commits agrupados e as evidências; você comenta no trecho, marca cada commit como lido e decide uma vez, e o agente responde e reabre | [docs/reviewnotator.md](docs/reviewnotator.md) |
| **plannotator**: a revisão do plano antes da execução, numa tela local | [docs/plannotator.md](docs/plannotator.md) |
| **ai-usage-monitor** (opcional): uso das assinaturas (Claude, Codex, agy…) em SQLite, com histórico filtrável no navegador | [docs/usage.md](docs/usage.md) |

## Instalar

```sh
git clone <url-deste-repositório> ~/.ai-setup
git clone <seu-repositório-privado> ~/.ai-setup/sync      # GLOBAL.md, máquinas, skills pessoais
sh ~/.ai-setup/install.sh
echo '. "$HOME/.ai-setup/adapters/shell/aliases.sh"' >> ~/.bashrc
sh ~/.ai-setup/doctor.sh                                   # até sair sem FALHA
```

Passo a passo, com o ai-memory e a segunda conta do Claude: [docs/instalacao.md](docs/instalacao.md).

## Mapa

```
~/.ai-setup/
├── install.sh             põe cada arquivo no lugar (idempotente)
├── doctor.sh              confere tudo, não conserta nada
├── adapters/
│   ├── MANIFEST           o que é symlink, o que é cópia, e para onde
│   ├── claude/            CLAUDE.md, settings.json, ccstatusline/ (status line), hooks/ (instrução de pasta via Bash)
│   ├── codex/             AGENTS.md, hook SessionStart, perfil AppArmor
│   ├── opencode/          opencode.jsonc, AGENTS.md
│   ├── antigravity/       skills.json, settings.json, apparmor/ (sandbox), plugin/ (regras e hook só do agy)
│   ├── kiro/              ai-memory.md (steering)
│   ├── playwright/        cli.config.json (config global do playwright-cli)
│   ├── plannotator/       config.json (chaves governadas: sem compartilhar, Inbox só no Claude)
│   ├── git/ignore         gitignore global
│   └── shell/aliases.sh   claude2, xclaude, xclaude2, xcodex, xagy, xkiro
├── skills/                skills nossas e copiadas (UPSTREAM.md: origem e versão)
├── bin/                   orq, claude-bridge, reviewnotator, ai-usage, ai-usage-monitor, roteiro-verifica, handoff-copia, verbosidade
├── apps/                  os programas que construímos; cada um com seu lançador em bin/
│   ├── orq/               o orq em Rust: motor, painel do terminal (ratatui) e os testes
│   ├── claude-bridge/     API estilo OpenAI sobre o claude -p, para o ai-memory
│   └── usage/             coletores do ai-usage, o ai-usage-monitor e a página dele
├── docs/                  um doc por funcionalidade
├── tests/                 test_install.sh (install.sh com HOME falso), test_instrucao_da_pasta.py (o hook)
├── sync/                  seu repositório privado, ignorado por este
│   ├── memory/GLOBAL.md   quem você é, em qualquer máquina
│   ├── memory/machine/    um <host>.md por máquina
│   ├── MANIFEST           entradas pessoais (lido antes do adapters/MANIFEST)
│   ├── instrucoes/        um registro por projeto revisado: medidas, decisões e pendências
│   └── skills/            skills pessoais
└── local/                 estado desta máquina (machine.md, handoffs)
```

## Princípios

- **Uma fonte por coisa.** Instrução no `GLOBAL.md`, comportamento em `skills/`, memória no ai-memory. Nada
  repetido em plugin ou em memória nativa de ferramenta.
- **Mecanismo nativo de cada ferramenta.** Nenhuma depende de o modelo lembrar de ler um arquivo.
- **Neutro.** Este repositório não guarda nada pessoal nem de empresa: isso vai no seu `sync/`.
- **Verificável.** O `doctor.sh` aponta o que saiu do lugar, inclusive o que um instalador reescreveu por baixo,
  e imprime o comando que resolve.

## Resultado

- Uma memória só, que as cinco ferramentas escrevem e leem, com busca reordenada por LLM.
- Uma fonte só de comportamento, que chega às cinco do mesmo jeito.
- Contexto fixo por sessão do Claude caiu de ~18 KB para ~9 KB ao trocar plugin por skill.
- Filas inteiras de tarefas rodando sem supervisão, com revisão e conselho, e o `git push` com você.
