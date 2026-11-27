# Herdr

Multiplexador de terminal feito para agentes de IA ([herdr.dev](https://herdr.dev), repo
`herdrdev/herdr`, Apache 2.0). Funciona como o tmux ou o Zellij (split livre, abas, workspaces,
sessões que sobrevivem ao fechar a janela). A diferença é que cada pane sabe se o agente dentro dele
está **trabalhando, bloqueado ou pronto**, e a sidebar mostra isso para todos os agentes de uma vez.

Em teste desde 2026-11-27 (v0.9.5), dentro do terminal integrado do VS Code. Ainda não entra no
`install.sh`.

## Conceitos

| Nível | O que é |
|---|---|
| **Sessão** | O servidor do Herdr. Continua rodando quando você desanexa ou fecha o VS Code |
| **Workspace** | Um grupo de abas, normalmente um por projeto. Aparece na sidebar |
| **Aba** | Um layout de panes dentro do workspace |
| **Pane** | Um terminal. Divide na horizontal e na vertical, à vontade |

O layout (workspaces, abas, panes, diretório, foco) volta depois de reiniciar o servidor. Os
processos não voltam, exceto agentes com integração (o Claude Code retoma a conversa).

## Atalhos

O prefixo é `Ctrl+B`: aperte, solte e depois aperte a tecla da ação.

### Do Terminator (só com o foco no terminal do VS Code)

| Atalho | Ação | Envia |
|---|---|---|
| `Ctrl+Shift+E` | Divide lado a lado | `Ctrl+B v` |
| `Ctrl+Shift+O` | Divide um em cima do outro | `Ctrl+B -` |
| `Ctrl+Shift+W` | Fecha o pane | `Ctrl+B x` |
| `Ctrl+Shift+T` | Nova aba | `Ctrl+B c` |

Com o foco no editor, esses atalhos seguem com a função normal do VS Code (Explorer, busca de
símbolo, fechar janela, reabrir editor).

### Panes

| Atalho | Ação |
|---|---|
| `Ctrl+B v` | Divide lado a lado |
| `Ctrl+B -` | Divide um em cima do outro |
| `Ctrl+B h` `j` `k` `l` | Vai para o pane da esquerda, de baixo, de cima, da direita |
| `Ctrl+B Tab` / `Shift+Tab` | Próximo / anterior pane |
| `Ctrl+B z` | Zoom: pane em tela cheia e volta |
| `Ctrl+B r` | Modo de redimensionar |
| `Ctrl+B x` | Fecha o pane |
| `Ctrl+B Shift+P` | Renomeia o pane |
| `Ctrl+B e` | Abre o histórico (scrollback) no editor |
| `Ctrl+B [` | Modo de cópia |

### Abas

| Atalho | Ação |
|---|---|
| `Ctrl+B c` | Nova aba |
| `Ctrl+B n` / `p` | Próxima / anterior |
| `Ctrl+B 1`…`9` | Vai direto para a aba |
| `Ctrl+B Shift+T` | Renomeia |
| `Ctrl+B Shift+X` | Fecha a aba |

### Workspaces, agentes e sessão

| Atalho | Ação |
|---|---|
| `Ctrl+B Shift+N` | Novo workspace |
| `Ctrl+B w` | Escolhe o workspace |
| `Ctrl+B Shift+W` | Renomeia o workspace |
| `Ctrl+B Shift+D` | Fecha o workspace |
| `Ctrl+B Shift+G` | Novo workspace num git worktree |
| `Ctrl+B g` | Vai para qualquer lugar (goto) |
| `Ctrl+B b` | Mostra ou esconde a sidebar com o estado dos agentes |
| `Ctrl+B o` | Abre o pane da última notificação |
| `Ctrl+B s` | Configurações |
| `Ctrl+B q` | Desanexa: tudo segue rodando. Para voltar, `herdr` |
| `Ctrl+B Shift+R` | Recarrega o `config.toml` |
| `Ctrl+B ?` | Ajuda com todos os atalhos |

## Agentes

- Estado na sidebar: `working` (trabalhando), `blocked` (esperando aprovação), `idle` (pronto ou
  parado). O `blocked` só reconhece telas de aprovação conhecidas; um prompt desconhecido aparece
  como `idle`.
- Claude Code: a integração (`herdr integration install claude`) coloca um hook em
  `~/.claude/hooks/herdr-agent-state.sh` e um `SessionStart` no `~/.claude/settings.json`. Fora do
  Herdr o hook sai sem fazer nada. Confira com `herdr integration status`.
- Codex, OpenCode, Cursor e outros têm integração própria (`herdr integration install <nome>`).
- Agente rodando dentro de um tmux, dentro do Herdr, fica invisível para ele.

## Linha de comando

| Comando | Para quê |
|---|---|
| `herdr` | Abre ou reanexa a sessão padrão |
| `herdr --session <nome>` | Abre ou reanexa uma sessão com nome |
| `herdr session list` / `stop <nome>` | Lista / para sessões |
| `herdr status` | Estado do cliente e do servidor |
| `herdr server stop` | Para o servidor (mata os processos) |
| `herdr agent list` | Agentes e o estado de cada um |
| `herdr agent wait <id> …` | Espera um agente chegar a um estado |
| `herdr worktree create` | Cria um git worktree e abre num workspace |
| `herdr update` | Atualiza o binário |

`herdr pane`, `herdr agent` e `herdr api` também deixam um agente controlar panes (ler saída,
mandar texto, dividir). O `herdr --skill` imprime a skill para isso.

## Configuração

Arquivo opcional em `~/.config/herdr/config.toml` (TOML). `herdr --default-config` mostra tudo
comentado. O que vale conhecer:

- `[theme] name`: `catppuccin` (padrão), `tokyo-night`, `dracula`, `nord`, `gruvbox`, `one-dark`…
- `[terminal] new_cwd`: diretório de pane novo (`follow` herda o pane de origem).
- `[keys]`: troca qualquer atalho. `prefix+x` exige o prefixo; `ctrl+alt+x` funciona direto.
- `[[keys.command]]`: atalho que roda um comando num popup, pane ou em segundo plano (ex.: `lazygit`).

## Como está ligado ao VS Code

Em `~/.config/Code/User/settings.json`:

- Perfil `herdr` como padrão (`terminal.integrated.defaultProfile.linux`), apontando para
  `bin/herdr-here`: todo terminal novo abre no Herdr **no workspace da pasta do VS Code**. Ele
  procura um workspace com algum pane nesse diretório e, se não houver, cria um com o nome da pasta.
  O perfil `bash` fica no menu ao lado do **+**.
- Tasks e debug rodam num bash comum (`terminal.integrated.automationProfile.linux`).
- Botão direito abre só o menu do Herdr (`terminal.integrated.rightClickBehavior: "nothing"`).
  Vale para todo terminal: num `bash` puro também não há menu do VS Code.
- `Ctrl+B` com o foco no terminal vai para o Herdr, não esconde a sidebar
  (`terminal.integrated.commandsToSkipShell`).

Em `~/.config/Code/User/keybindings.json`: os quatro atalhos do Terminator, com
`workbench.action.terminal.sendSequence` e `when: terminalFocus`. Num terminal `bash` puro, eles
digitam lixo no prompt.

Todas as janelas do VS Code anexam na mesma sessão, um workspace por projeto. O foco é do servidor:
com duas janelas abertas, trocar de workspace numa troca na outra também.

## Instalar e remover

Instalado sem `curl | sh`: binário da release (`gh release download -R herdrdev/herdr -p
herdr-linux-x86_64`), sha256 conferido contra o digest do GitHub, em `~/.local/bin/herdr`.

Remover: `herdr integration uninstall claude`, `herdr server stop`, `rm ~/.local/bin/herdr`,
`rm -rf ~/.config/herdr`, e apagar as linhas do Herdr nos dois arquivos do VS Code.
