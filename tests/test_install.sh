#!/bin/sh
# Roda o install.sh numa cópia do repositório com HOME falso. Uso: sh tests/test_install.sh
set -u
REPO=$(cd "$(dirname "$0")/.." && pwd -P)
falhas=0
ok()  { printf 'ok    %s\n' "$*"; }
bad() { printf 'FALHA %s\n' "$*"; falhas=1; }

# Cópia sem .git, sync/ e local/ (pessoais), com o mínimo de sync/ que o install exige.
novo() {
	t=$(mktemp -d)
	mkdir -p "$t/repo" "$t/home"
	tar -C "$REPO" --exclude=./.git --exclude=./sync --exclude=./local -cf - . | tar -C "$t/repo" -xf -
	mkdir -p "$t/repo/sync/memory/machine"
	echo '# global' > "$t/repo/sync/memory/GLOBAL.md"
	echo "$t"
}
# CLIs do npm e cargo de mentira no PATH: o teste não instala nem compila nada de verdade nesta máquina.
instala() {
	mkdir -p "$1/stub"
	for b in npm ccstatusline playwright-cli; do printf '#!/bin/sh\n' > "$1/stub/$b"; chmod +x "$1/stub/$b"; done
	printf '#!/bin/sh\necho "$@" >> "%s/cargo.log"\n' "$1" > "$1/stub/cargo"; chmod +x "$1/stub/cargo"
	HOME="$1/home" PATH="$1/stub:$PATH" sh "$1/repo/install.sh" >/dev/null 2>&1
}

# 1. Sem sync/MANIFEST: comportamento de sempre.
t=$(novo)
instala "$t" && ok "sem sync/MANIFEST: sai 0" || bad "sem sync/MANIFEST: saiu com erro"
[ "$(readlink -f "$t/home/.claude/skills/brainstorming")" = "$t/repo/skills/brainstorming" ] \
	&& ok "sem sync/MANIFEST: skill pública linkada" || bad "sem sync/MANIFEST: link errado"
rm -rf "$t"

# 2. sync/MANIFEST com o mesmo destino: vale o pessoal.
t=$(novo)
mkdir -p "$t/repo/sync/skills/x"
printf 'link\tskills/x\t.claude/skills/brainstorming\n' > "$t/repo/sync/MANIFEST"
instala "$t" && ok "com sync/MANIFEST: sai 0" || bad "com sync/MANIFEST: saiu com erro"
[ "$(readlink -f "$t/home/.claude/skills/brainstorming")" = "$t/repo/sync/skills/x" ] \
	&& ok "com sync/MANIFEST: o pessoal vence" || bad "com sync/MANIFEST: o público venceu"
rm -rf "$t"

# 2b. Conta 2: as regras por caminho são as mesmas da conta 1.
t=$(novo)
mkdir -p "$t/repo/sync/claude/rules" "$t/home/.claude2"
echo '# ui' > "$t/repo/sync/claude/rules/ui.md"
printf 'link\tclaude/rules/ui.md\t.claude/rules/ui.md\n' > "$t/repo/sync/MANIFEST"
instala "$t"
[ "$(cat "$t/home/.claude2/rules/ui.md" 2>/dev/null)" = '# ui' ] \
	&& ok "conta 2: enxerga as regras da conta 1" || bad "conta 2: sem .claude2/rules"
rm -rf "$t"

# 2c. orq com a fonte mais nova que o binário: recompila, menos com fila rodando.
t=$(novo)
mkdir -p "$t/stub" "$t/repo/apps/orq/target/release"
printf '#!/bin/sh\n' > "$t/repo/apps/orq/target/release/orq"; chmod +x "$t/repo/apps/orq/target/release/orq"
touch -t 202001010000 "$t/repo/apps/orq/target/release/orq"
processo() { printf '#!/bin/sh\necho "orq /x/target/release/orq %s"\n' "$1" > "$t/stub/ps"; chmod +x "$t/stub/ps"; }
processo '_engine /fila/runs/1'
instala "$t" && ok "orq: fila rodando não é erro" || bad "orq: fila rodando saiu com erro"
[ ! -e "$t/cargo.log" ] && ok "orq: com fila rodando não recompila" || bad "orq: recompilou com fila rodando"
processo attach
instala "$t"
[ -e "$t/cargo.log" ] && ok "orq: só com o painel aberto recompila" || bad "orq: não recompilou"
rm -rf "$t"

# 3. copy com @HOME@: destino que era symlink vira arquivo renderizado; a origem não muda.
t=$(novo)
mkdir -p "$t/repo/sync/cfg" "$t/home/.cfg"
echo '@HOME@/x' > "$t/repo/sync/cfg/f.txt"
printf 'copy\tcfg/f.txt\t.cfg/f.txt\n' > "$t/repo/sync/MANIFEST"
ln -s "$t/repo/sync/cfg/f.txt" "$t/home/.cfg/f.txt"
instala "$t"
[ ! -L "$t/home/.cfg/f.txt" ] && [ "$(cat "$t/home/.cfg/f.txt")" = "$t/home/x" ] \
	&& ok "copy: renderiza @HOME@ e troca o link por arquivo" || bad "copy: destino não renderizado"
[ "$(cat "$t/repo/sync/cfg/f.txt")" = '@HOME@/x' ] && ok "copy: origem intacta" || bad "copy: escreveu na origem"

# 4. O "aceitar" do doctor devolve @HOME@ à origem.
echo "$t/home/y" > "$t/home/.cfg/f.txt"
touch -d '+1 min' "$t/home/.cfg/f.txt"
aceitar=$(HOME="$t/home" sh "$t/repo/doctor.sh" 2>/dev/null | grep -A1 'Para aceitar' | tail -1 | sed 's/^nota *//')
[ -n "$aceitar" ] && HOME="$t/home" sh -c "$aceitar"
[ "$(cat "$t/repo/sync/cfg/f.txt")" = '@HOME@/y' ] \
	&& ok "doctor: aceitar grava @HOME@" || bad "doctor: aceitar deixou caminho real ($(cat "$t/repo/sync/cfg/f.txt"))"
rm -rf "$t"

# 5. Kiro: steering e skills por link; diretório real pré-existente vai para local/backups/.
t=$(novo)
mkdir -p "$t/home/.kiro/skills/brainstorming"
instala "$t"
for f in global machine ai-memory; do
	[ -e "$t/home/.kiro/steering/$f.md" ] && ok "kiro: steering $f.md resolve" || bad "kiro: steering $f.md ausente"
done
[ "$(readlink -f "$t/home/.kiro/skills/brainstorming")" = "$t/repo/skills/brainstorming" ] \
	&& ok "kiro: skill linkada" || bad "kiro: skill não linkada"
[ -d "$t/repo/local/backups/.kiro/skills/brainstorming.pre-ai-setup" ] && ok "kiro: diretório real guardado" || bad "kiro: diretório real perdido"
[ ! -e "$t/home/.kiro/skills/brainstorming.pre-ai-setup" ] && ok "kiro: backup fora da pasta de skills" || bad "kiro: backup ficou na pasta de skills"
rm -rf "$t"

# 6. doctor: Kiro presente sem hooks acusa; Kiro ausente não acusa.
t=$(novo)
instala "$t"
mkdir -p "$t/bin" && printf '#!/bin/sh\n' > "$t/bin/kiro-cli" && chmod +x "$t/bin/kiro-cli"
HOME="$t/home" PATH="$t/bin:/usr/bin:/bin" sh "$t/repo/doctor.sh" 2>/dev/null | grep -q '^FALHA kiro: hooks' \
	&& ok "doctor: kiro sem hooks acusa" || bad "doctor: kiro sem hooks passou"
HOME="$t/home" PATH="$t/bin:/usr/bin:/bin" sh "$t/repo/doctor.sh" 2>/dev/null | grep -q '^FALHA kiro: engine' \
	&& ok "doctor: kiro sem engine v3 acusa" || bad "doctor: kiro sem engine v3 passou"
HOME="$t/home" PATH="/usr/bin:/bin" sh "$t/repo/doctor.sh" 2>/dev/null | grep -q '^FALHA kiro' \
	&& bad "doctor: acusou kiro sem kiro-cli" || ok "doctor: sem kiro-cli, sem FALHA do kiro"
rm -rf "$t"

# 7. Modo skill: uma linha vira o link nas três pastas de skills.
t=$(novo)
mkdir -p "$t/repo/sync/skills/minha"
printf 'skill\tskills/minha\n' > "$t/repo/sync/MANIFEST"
instala "$t"
for h in .claude .agents .kiro; do
	[ "$(readlink -f "$t/home/$h/skills/minha")" = "$t/repo/sync/skills/minha" ] \
		&& ok "skill: link em $h/skills" || bad "skill: sem link em $h/skills"
done
HOME="$t/home" sh "$t/repo/doctor.sh" 2>/dev/null | grep -q '^ok    link  .kiro/skills/minha' \
	&& ok "skill: doctor confere os três links" || bad "skill: doctor não viu o modo skill"
rm -rf "$t"

# 8. Referência parcial (só as chaves governadas, como o config.json do plannotator): o install cria o arquivo, e
#    as dicas do doctor mesclam. Copiar o arquivo inteiro apagaria o que a ferramenta gravou no vivo, ou levaria o
#    vivo inteiro para a referência.
t=$(novo)
instala "$t"
c="$t/home/.plannotator/config.json"; r="$t/repo/adapters/plannotator/config.json"
[ -f "$c" ] && ok "plannotator: install cria config.json" || bad "plannotator: install não criou o config.json"
printf '{"share":"enabled","displayOptions":{"x":1}}\n' > "$c"
dica() { HOME="$t/home" sh "$t/repo/doctor.sh" 2>/dev/null | grep -A1 "$1" | tail -1 | sed 's/^nota *//'; }
aplicar=$(dica 'Para aplicar sem perder')
[ -n "$aplicar" ] && HOME="$t/home" sh -c "$aplicar"
[ "$(jq -c '[.share, .displayOptions.x, .inboxTool]' "$c" 2>/dev/null)" = "$(jq -c '[.share, 1, .inboxTool]' "$r")" ] \
	&& ok "doctor: aplicar mescla as chaves governadas e mantém o resto" || bad "doctor: aplicar não mesclou ($(cat "$c"))"
HOME="$t/home" sh "$t/repo/doctor.sh" 2>/dev/null | grep -q '^ok    copy  .plannotator/config.json' \
	&& ok "doctor: depois de aplicar, config.json confere" || bad "doctor: config.json ainda difere depois de aplicar"
printf '{"share":"enabled","displayOptions":{"x":1}}\n' > "$c"
aceitar=$(dica 'Para aceitar só essas chaves')
[ -n "$aceitar" ] && HOME="$t/home" sh -c "$aceitar"
[ "$(jq -c 'keys' "$r" 2>/dev/null)" = '["inboxTool","share"]' ] && [ "$(jq -r .share "$r")" = enabled ] \
	&& ok "doctor: aceitar leva só as chaves governadas à referência" || bad "doctor: aceitar gravou outra coisa ($(jq -c keys "$r" 2>&1))"
rm -rf "$t"

# 9. Skill renomeada ou removida: o link quebrado que aponta para dentro do repositório sai no install seguinte.
#    Link quebrado que aponta para fora não é do ai-setup e fica.
t=$(novo)
instala "$t"
ln -s "$t/repo/skills/nao-existe-mais" "$t/home/.claude/skills/nao-existe-mais"
ln -s "$t/fora/qualquer" "$t/home/.claude/skills/de-fora"
instala "$t"
[ ! -L "$t/home/.claude/skills/nao-existe-mais" ] && ok "skill removida: o link quebrado do repositório sai" \
	|| bad "skill removida: o link quebrado continua"
[ -L "$t/home/.claude/skills/de-fora" ] && ok "skill removida: link quebrado de fora fica" \
	|| bad "skill removida: apagou um link que não é do repositório"
rm -rf "$t"

exit $falhas
