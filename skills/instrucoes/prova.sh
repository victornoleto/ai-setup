#!/usr/bin/env bash
# Roda as mesmas tarefas com as instruções de antes e de depois, em worktrees descartáveis, e guarda os diffs.
#
#   prova.sh <repo> <commit antes> <commit depois> <pasta de saída> <tarefa.txt>...
#
# Cada tarefa é um arquivo com o pedido, escrito como o dono escreveria. O agente só lê e edita arquivo da worktree:
# teste, build, banco e commit não estão liberados. Custa ~US$ 1 por tarefa e por lado (teto de US$ 3).
# As sessões entram no ai-memory como qualquer outra: vão marcadas como automação e a lista sai no fim.
set -eu
[ $# -ge 5 ] || { sed -n '2,7p' "$0"; exit 2; }
repo=$(realpath "$1") antes=$2 depois=$3
mkdir -p "$4"; saida=$(realpath "$4"); shift 4
tarefas=(); for t in "$@"; do tarefas+=("$(realpath "$t")"); done

lado() { # <rótulo> <commit>
	# Ao lado do repositório, para herdar as instruções das pastas de cima. O nome não começa pelo do projeto, senão
	# o medir.py contaria a prova como sessão dele.
	local dir; dir="$(dirname "$repo")/prova-$1-$(basename "$repo")"
	git -C "$repo" worktree add -q --detach "$dir" "$2" >&2
	for t in "${tarefas[@]}"; do
		local nome; nome="$saida/$(basename "$t" .txt)-$1"
		(cd "$dir" && AI_MEMORY_SESSION_ORIGIN=automation timeout 1200 claude -p "$(cat "$t")
Só escreva os arquivos: não rode teste, build, lint, migration nem servidor, e não faça commit." \
			--output-format json --max-budget-usd 3 --permission-mode acceptEdits \
			--allowedTools Read Edit Write Skill "Bash(cd:*)" "Bash(ls:*)" "Bash(cat:*)" "Bash(head:*)" "Bash(tail:*)" \
			"Bash(sed -n:*)" "Bash(rg:*)" "Bash(grep:*)" "Bash(cut:*)" "Bash(sort:*)" "Bash(wc:*)" "Bash(echo:*)" \
			"Bash(git grep:*)" "Bash(git log:*)" "Bash(git show:*)" "Bash(git diff:*)" "Bash(git status:*)" \
			</dev/null >"$nome.json" 2>"$nome.err") || true
		git -C "$dir" add -A && git -C "$dir" diff --cached >"$nome.diff"
		git -C "$dir" reset -q --hard && git -C "$dir" clean -fdq
		jq -r --arg n "$(basename "$nome")" '"\($n): \(.subtype), \(.num_turns) turnos, US$ \(.total_cost_usd * 100 | round / 100), \(.permission_denials | length) negadas, sessão \(.session_id)"' \
			"$nome.json" || echo "$(basename "$nome"): sem resultado, veja $nome.err"
	done
	git -C "$repo" worktree remove --force "$dir"
}

lado antes "$antes" &
lado depois "$depois" &
wait
echo "diffs em $saida"
