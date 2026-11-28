# Zellij

Multiplexador de terminal ([zellij.dev](https://zellij.dev), repo `zellij-org/zellij`, MIT). Cada aba
do terminal do VS Code abre uma sessão própria do Zellij, que você divide como quiser. Em uso desde
2026-11-28.

Instalado em `~/.local/bin/zellij` (v0.46.1, binário `no-web` da release, sha256 conferido). Ainda
não entra no `install.sh`.

## Como funciona aqui

- **Uma sessão por aba do VS Code.** Fechar a aba encerra a sessão (`on_force_close "quit"`), sem
  sobras para restaurar. Nada de outro projeto aparece.
- **Começa travado** (preset `unlock-first`): todo `Ctrl+letra` vai para o VS Code ou para o
  programa. A barra de baixo mostra `LOCKED`.
- **`Ctrl+G` destrava.** Depois uma letra escolhe o modo, e a barra mostra as teclas disponíveis.
  Ao terminar a ação, ele volta a travar sozinho.
- Mouse: clique escolhe o pane, arrastar a borda redimensiona, botão direito abre o menu do Zellij.
  Com `Shift` segurado, a seleção de texto é a do VS Code.

## Atalhos

### Do Terminator (só com o foco no terminal do VS Code)

| Atalho | Ação | Envia |
|---|---|---|
| `Ctrl+Shift+E` | Divide lado a lado | `Ctrl+G p r` |
| `Ctrl+Shift+O` | Divide um em cima do outro | `Ctrl+G p d` |
| `Ctrl+Shift+W` | Fecha o pane | `Ctrl+G p x` |
| `Ctrl+Shift+T` | Nova aba | `Ctrl+G t n` |

Com o foco no editor, esses atalhos seguem com a função normal do VS Code.

### Sem destravar

| Atalho | Ação |
|---|---|
| `Alt+←↑↓→` | Muda de pane (nas pontas, muda de aba) |

### Depois de `Ctrl+G`

| Tecla | Modo | Exemplos |
|---|---|---|
| `p` | Pane | `f` tela cheia, `w` panes flutuantes, `c` renomear |
| `t` | Aba | `←→` muda, `r` renomear, `x` fecha |
| `r` | Redimensionar | setas |
| `s` | Rolagem | setas, `PgUp/PgDn`, `/` busca |

`Esc` volta sem fazer nada.

## Arquivos

- `~/.config/zellij/config.kdl`: preset, sessão por aba, sem dicas na abertura.
- `~/.config/Code/User/settings.json`: perfil `zellij` como padrão. Tasks e debug rodam num bash
  comum, e o perfil `bash` fica no menu do `+`.
- `~/.config/Code/User/keybindings.json`: os quatro atalhos do Terminator.

Na primeira execução o Zellij abre um assistente de boas-vindas que engole as teclas. Aqui ele foi
dispensado com `Ctrl+C` ("Don't Show Again"). Em máquina nova, repita isso uma vez.
