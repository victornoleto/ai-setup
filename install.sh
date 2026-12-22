#!/bin/sh
# Põe cada arquivo de configuração no lugar onde a ferramenta procura, conforme
# adapters/MANIFEST (e sync/MANIFEST, se existir). Idempotente: rodar de novo não estraga nada.
set -eu

SETUP=$(cd "$(dirname "$0")" && pwd -P)
host=$(hostname)
rc=0

say() { printf '%s\n' "$*"; }

# --- machine.md: qual arquivo desta máquina o adaptador carrega ---
if [ ! -e "$SETUP/local/machine.md" ]; then
	target="$SETUP/sync/memory/machine/$host.md"
	if [ ! -f "$target" ]; then
		mkdir -p "$(dirname "$target")"
		cat > "$target" <<TPL
# Machine: $host

Fatos verdadeiros só desta máquina. O \`GLOBAL.md\` carrega o que vale em qualquer uma.

## This Machine

(preencher: como root funciona aqui, o que só o usuário consegue fazer no terminal)

## Conventions Tied To This Machine

(preencher: onde mora a documentação desta máquina, exceções de diretório)
TPL
		say "criado $target — preencha antes de confiar nele"
	fi
	mkdir -p "$SETUP/local"   # ignorado pelo git: não existe num clone novo
	ln -sfn "../sync/memory/machine/$host.md" "$SETUP/local/machine.md"
	say "local/machine.md -> machine/$host.md"
fi

# Entradas do MANIFEST, uma por linha: modo<TAB>origem absoluta<TAB>destino. Primeiro o
# sync/MANIFEST (pessoal, origem relativa a sync/), depois o adapters/MANIFEST (relativa a
# adapters/); destino repetido fica com a primeira, então o pessoal sobrepõe o público.
manifest_lines() {
	for base in "$SETUP/sync" "$SETUP/adapters"; do
		[ -f "$base/MANIFEST" ] || continue
		while IFS='	' read -r mode src dst; do
			case "${mode:-}" in
			''|\#*) continue ;;
			skill)   # uma linha, três links: Claude, ~/.agents (Codex, OpenCode, agy) e Kiro
				for h in .claude .agents .kiro; do
					printf 'link\t%s\t%s\n' "$base/$src" "$h/skills/$(basename "$src")"
				done ;;
			*) printf '%s\t%s\t%s\n' "$mode" "$base/$src" "$dst" ;;
			esac
		done < "$base/MANIFEST"
	done | awk -F'\t' '!seen[$3]++'
}

# --- adaptadores ---
while IFS='	' read -r mode src dst; do
	from=$(realpath -m "$src")
	to="$HOME/$dst"
	[ -e "$from" ] || { say "FALTA no repositório: ${src#"$SETUP"/}"; rc=1; continue; }
	mkdir -p "$(dirname "$to")"
	case "$mode" in
	link)
		if [ -L "$to" ] && [ "$(readlink -f "$to")" = "$from" ]; then
			continue
		fi
		# Backup fora do destino: ao lado dele, numa pasta de skills, viraria skill duplicada.
		if [ -e "$to" ] && [ ! -L "$to" ]; then
			bak="$SETUP/local/backups/$dst.pre-ai-setup"
			mkdir -p "$(dirname "$bak")" && rm -rf "$bak" && mv "$to" "$bak"
			say "guardado local/backups/$dst.pre-ai-setup (era arquivo real)"
		fi
		ln -sfn "$from" "$to"
		say "link  $dst"
		;;
	copy)
		# A referência guarda @HOME@ no lugar do caminho do usuário; aqui vira o $HOME real.
		# Destino que ainda é symlink (modo link antigo) vira arquivo, sem escrever na origem.
		[ -L "$to" ] && rm "$to"
		if [ ! -e "$to" ]; then
			sed "s|@HOME@|$HOME|g" "$from" > "$to"
			say "copy  $dst (criado)"
		elif ! sed "s|@HOME@|$HOME|g" "$from" | cmp -s - "$to"; then
			say "difere $dst — a ferramenta reescreveu; resolva com doctor.sh"
		fi
		;;
	*) say "modo desconhecido no MANIFEST: $mode"; rc=1 ;;
	esac
done <<EOF
$(manifest_lines)
EOF

# Skill renomeada ou removida deixa o link antigo quebrado. Sai o link cujo alvo era deste repositório e não
# existe mais; link quebrado que aponta para fora não é nosso e fica.
for d in .claude .agents .kiro; do
	for l in "$HOME/$d/skills"/*; do
		[ -L "$l" ] && [ ! -e "$l" ] || continue
		case "$(readlink "$l")" in
		"$SETUP"/*) rm "$l"; say "link  $d/skills/$(basename "$l") removido (o alvo saiu do repositório)" ;;
		esac
	done
done

# --- CLIs do npm global ---
npm_global() {   # binário pacote
	command -v "$1" >/dev/null 2>&1 && return 0
	if command -v npm >/dev/null 2>&1 && npm install -g "$2" >/dev/null; then say "npm   $2 instalado"
	else say "FALTA $1 no PATH: npm install -g $2"; rc=1; return 1; fi
}
npm_global ccstatusline ccstatusline || :   # status line do Claude (statusLine.command)

# A skill do playwright-cli acompanha a versão da CLI: recopiada a cada install. Cópia real só em
# ~/.agents/skills (Codex, OpenCode, agy); Claude e Kiro ganham link, como as outras skills.
if npm_global playwright-cli @playwright/cli; then
	rm -rf "$HOME/.agents/skills/playwright-cli"
	playwright-cli install --skills=agents --global </dev/null >/dev/null
	for d in .claude .kiro; do
		mkdir -p "$HOME/$d/skills"
		ln -sfn "$HOME/.agents/skills/playwright-cli" "$HOME/$d/skills/playwright-cli"
	done
fi

# --- orq: binário Rust, compilado aqui só quando falta ou a fonte é mais nova (~1 min na primeira vez) ---
# Com fila rodando, espera: o motor passa ao Claude o caminho do próprio executável, e a troca do binário o invalida.
ORQ="$SETUP/apps/orq"
orq_rodando() { ps -eo comm=,args= | awk '$1 ~ /(^|\/)orq$/ && $3 != "attach" { r = 1 } END { exit !r }'; }
if [ -x "$ORQ/target/release/orq" ] && [ -z "$(find "$ORQ/src" "$ORQ/prompts" "$ORQ/schemas" "$ORQ/defaults" "$ORQ/orq.toml" "$ORQ/Cargo.toml" -newer "$ORQ/target/release/orq" -print -quit)" ]; then :
elif [ -x "$ORQ/target/release/orq" ] && orq_rodando; then say "orq   fila rodando: não recompilei; rode sh install.sh de novo quando ela acabar"
elif ! command -v cargo >/dev/null 2>&1; then say "FALTA cargo no PATH (https://rustup.rs): o orq não foi compilado"; rc=1
elif cargo build --release --quiet --manifest-path "$ORQ/Cargo.toml"; then say "orq   binário compilado"
else say "FALHA ao compilar o orq: cargo build --release --manifest-path $ORQ/Cargo.toml"; rc=1; fi

# --- segunda conta do Claude Code (opcional: só se ~/.claude2 existir) ---
# CLAUDE_CONFIG_DIR=~/.claude2 isola credencial e .claude.json; o resto é symlink para ~/.claude,
# então instrução, settings, skills, plugins e histórico são os mesmos nas duas contas.
if [ -d "$HOME/.claude2" ]; then
	mkdir -p "$HOME/.claude/commands" "$HOME/.claude/agents" "$HOME/.claude/rules"
	for e in CLAUDE.md settings.json plugins skills projects commands agents rules; do
		to="$HOME/.claude2/$e"
		[ -L "$to" ] && [ "$(readlink "$to")" = "$HOME/.claude/$e" ] && continue
		if [ -e "$to" ] && [ ! -L "$to" ]; then
			mv "$to" "$to.pre-ai-setup"
			say "guardado .claude2/$e.pre-ai-setup (era arquivo real)"
		fi
		ln -sfn "$HOME/.claude/$e" "$to"
		say "link  .claude2/$e -> .claude/$e"
	done
fi

# --- shell: o rc carrega aliases.sh, que traz os aliases (claude2, xclaude...) e o bin/ no PATH ---
grep -qs 'adapters/shell/aliases.sh' "$HOME/.bashrc" "$HOME/.zshrc" || {
	say ""; say "Faltam os aliases e o bin/ no PATH. Acrescente ao rc do shell:"
	say "  . \"\$HOME/.ai-setup/adapters/shell/aliases.sh\""
}

exit $rc
