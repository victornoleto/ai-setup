# Zellij

Multiplexador de terminal ([zellij.dev](https://zellij.dev), repo `zellij-org/zellij`, MIT): split
livre na horizontal e na vertical, abas, panes flutuantes, e uma barra embaixo com as teclas do modo
atual. Em uso desde 2026-11-28 (v0.46.1), dentro do terminal integrado do VS Code. Ainda não entra
no `install.sh`.

## Conceitos

| Nível | O que é |
|---|---|
| **Sessão** | Uma por aba do terminal do VS Code. Fechar a aba encerra a sessão |
| **Aba** | Um layout de panes dentro da sessão. Aparece na barra de cima |
| **Pane** | Um terminal. Divide na horizontal e na vertical, à vontade, ou flutua por cima |
| **Modo** | O que as teclas fazem agora. A barra de baixo mostra o modo e as teclas dele |

Cada aba do VS Code tem a sua sessão, então nada de outro projeto aparece. Nada é restaurado depois:
fechou a aba, acabou (`on_force_close "quit"`, `session_serialization false`).

## Atalhos

O Zellij começa **travado** (`LOCKED` na barra, preset `unlock-first`): todo `Ctrl+letra` vai para o
VS Code ou para o programa no pane. `Ctrl+G` destrava; depois uma letra escolhe o modo. Ao terminar
uma ação, ele volta a travar sozinho. `Esc` ou `Enter` travam sem fazer nada.

### Do Terminator (só com o foco no terminal do VS Code)

| Atalho | Ação | Envia |
|---|---|---|
| `Ctrl+Shift+E` | Divide lado a lado | `Ctrl+G p r` |
| `Ctrl+Shift+O` | Divide um em cima do outro | `Ctrl+G p d` |
| `Ctrl+Shift+W` | Fecha o pane | `Ctrl+G p x` |
| `Ctrl+Shift+T` | Nova aba | `Ctrl+G t n` |

Com o foco no editor, esses atalhos seguem com a função normal do VS Code (Explorer, busca de
símbolo, fechar janela, reabrir editor).

### Sem destravar

| Atalho | Ação |
|---|---|
| `Alt+←↑↓→` (ou `Alt+h j k l`) | Muda de pane. Nas pontas, muda de aba |
| `Alt+N` | Novo pane, onde couber |
| `Alt+F` | Mostra ou esconde os panes flutuantes |
| `Alt+=` / `Alt+-` | Aumenta / diminui o pane |
| `Alt+I` / `Alt+O` | Move a aba para a esquerda / direita |
| `Alt+[` / `Alt+]` | Troca o arranjo dos panes da aba |

### Panes (`Ctrl+G p`)

| Tecla | Ação |
|---|---|
| `r` / `d` | Divide à direita / embaixo |
| `n` | Novo pane, onde couber |
| `x` | Fecha o pane |
| `←↑↓→` ou `h j k l` | Muda de pane (fica no modo) |
| `f` | Tela cheia e volta |
| `a` | Novo pane flutuante |
| `w` | Mostra ou esconde os flutuantes |
| `e` | Pane flutuante vira fixo, ou o contrário |
| `c` | Renomeia o pane |
| `z` | Esconde ou mostra as bordas |

### Abas (`Ctrl+G t`)

| Tecla | Ação |
|---|---|
| `n` | Nova aba |
| `←→` ou `h l` | Anterior / próxima |
| `1`…`9` | Vai direto para a aba |
| `r` | Renomeia |
| `x` | Fecha a aba |
| `b` | Leva o pane atual para uma aba nova |
| `s` | Digita em todos os panes da aba ao mesmo tempo (liga e desliga) |

### Outros modos

| Atalho | Modo | O que faz |
|---|---|---|
| `Ctrl+G r` | Redimensionar | Setas aumentam o pane naquela direção, `-` diminui |
| `Ctrl+G m` | Mover | Setas trocam o pane de lugar |
| `Ctrl+G s` | Rolagem | Setas, `PgUp/PgDn`, `d`/`u` meia página, `f` busca, `e` abre o histórico no `$EDITOR`, `c` copia a saída do último comando |
| `Ctrl+G o` | Sessão | `d` desanexa, `r` renomeia |
| `Ctrl+G Ctrl+Q` | | Sai do Zellij e fecha todos os panes |

### Mouse

- Clique escolhe o pane. Rodinha rola o histórico.
- `Ctrl` + arrastar a borda redimensiona. Duplo clique na borda: tela cheia.
- Botão direito abre o menu do Zellij (novo pane, flutuar, renomear, fechar…).
- Selecionar texto copia (`copy_on_select`). Com `Shift` segurado, a seleção é a do VS Code.

## Linha de comando

| Comando | Para quê |
|---|---|
| `zellij` | Abre uma sessão nova (é o que o perfil do VS Code faz) |
| `zellij -s <nome>` | Abre uma sessão com nome |
| `zellij ls` | Lista sessões |
| `zellij attach <nome>` | Reanexa uma sessão desanexada |
| `zellij kill-session <nome>` / `kill-all-sessions` | Encerra sessões |
| `zellij action new-pane -d right` | Ações por script (`zellij action --help`) |
| `zellij setup --check` | Confere config, fonte e terminal |

## Configuração

Arquivo em `~/.config/zellij/config.kdl` (KDL). `zellij setup --dump-config` mostra tudo comentado,
e `zellij setup --dump-keybinds unlock-first` mostra os atalhos do preset. O que está ligado aqui:

- `keybinds preset="unlock-first"`: começa travado, `Ctrl+G` destrava. Atalho extra vai dentro desse
  bloco (ex.: `locked { bind "Alt t" { NewTab; } }`).
- `on_force_close "quit"` e `session_serialization false`: uma sessão por aba, sem restaurar.
- `show_startup_tips false` e `show_release_notes false`: abre direto no shell.

Vale conhecer: `theme`, `default_layout` (layouts por projeto em `~/.config/zellij/layouts/`, também
em KDL), `pane_frames`, `copy_command` (sem `xclip` aqui, a cópia vai pelo terminal via OSC 52).

## Como está ligado ao VS Code

Em `~/.config/Code/User/settings.json`:

- Perfil `zellij` como padrão (`terminal.integrated.defaultProfile.linux`), apontando para
  `~/.local/bin/zellij`. Todo terminal novo abre uma sessão própria, na pasta do VS Code. O perfil
  `bash` fica no menu ao lado do **+**.
- Tasks e debug rodam num bash comum (`terminal.integrated.automationProfile.linux`).
- Botão direito abre só o menu do Zellij (`terminal.integrated.rightClickBehavior: "nothing"`).
  Vale para todo terminal: num `bash` puro também não há menu do VS Code.
- `Ctrl+G` com o foco no terminal vai para o Zellij, não para "ir para a linha"
  (`terminal.integrated.commandsToSkipShell`).

Em `~/.config/Code/User/keybindings.json`: os quatro atalhos do Terminator, com
`workbench.action.terminal.sendSequence` e `when: terminalFocus`. Num terminal `bash` puro, eles
digitam lixo no prompt.

O Settings Sync do VS Code leva esses dois arquivos para as outras máquinas: instale o Zellij nelas
também, ou o terminal novo não abre.

## Instalar e remover

Instalado sem `curl | sh`: binário da release (`gh release download -R zellij-org/zellij -p
'zellij-no-web-x86_64-unknown-linux-musl.*'`), sha256 do binário conferido contra o `.sha256sum` da
release, em `~/.local/bin/zellij`. A variante `no-web` não traz o servidor web do Zellij.

Na primeira execução abre o assistente "Welcome to Zellij", que engole as teclas. Dispense uma vez
com `Ctrl+C` ("Don't Show Again").

Remover: `zellij kill-all-sessions`, `rm ~/.local/bin/zellij`, `rm -rf ~/.config/zellij
~/.cache/zellij`, e apagar as linhas do Zellij nos dois arquivos do VS Code.
