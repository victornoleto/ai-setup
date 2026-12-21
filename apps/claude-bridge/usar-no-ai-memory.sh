#!/bin/sh
# Aponta o servidor ai-memory para o claude-bridge e recria o container. Doc: docs/claude-bridge.md
# Guarda o server.env anterior em server.env.bak-antes-do-bridge (com a chave antiga: não apague
# se quiser voltar). Rode depois de `claude-bridge install`.
set -eu
env_file="$HOME/.config/ai-memory/server.env"
tok="$HOME/.config/claude-bridge/token"
url="http://172.17.0.1:49375/v1"
[ -s "$tok" ] || { echo "falta o token: rode claude-bridge install" >&2; exit 1; }
[ -f "$env_file" ] || { echo "falta $env_file (docs/ai-memory.md, seção 3)" >&2; exit 1; }
[ -f "$env_file.bak-antes-do-bridge" ] || cp -p "$env_file" "$env_file.bak-antes-do-bridge"
T=$(cat "$tok")
# Troca a linha se existir; acrescenta se faltar.
set_var() {
	if grep -q "^$1=" "$env_file"; then sed -i "s#^$1=.*#$1=$2#" "$env_file"; else echo "$1=$2" >>"$env_file"; fi
}
set_var AI_MEMORY_LLM_PROVIDER openai-compat
set_var AI_MEMORY_LLM_BASE_URL "$url"
set_var LLM_API_KEY "$T"
grep -q "^AI_MEMORY_LLM_MODEL=" "$env_file" || set_var AI_MEMORY_LLM_MODEL anthropic/claude-haiku-5.5
docker rm -f ai-memory >/dev/null 2>&1 || true
docker run -d --name ai-memory --restart unless-stopped \
	-p 127.0.0.1:49374:49374 -v ai-memory-data:/data \
	--env-file "$env_file" docker.io/akitaonrails/ai-memory:latest >/dev/null
echo "ok: ai-memory recriado apontando para $url"
