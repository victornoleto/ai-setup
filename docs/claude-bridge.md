# claude-bridge: o LLM do ai-memory pela assinatura do Claude Code

O servidor [ai-memory](ai-memory.md) usa um LLM para consolidar sessões e reordenar buscas. Ele não tem
provider para o CLI do Claude, e o token OAuth da assinatura é recusado pela Anthropic para apps de terceiros.
O claude-bridge resolve isso no host: expõe `/v1/chat/completions` no formato OpenAI e responde cada chamada
com um `claude -p` da conta logada nesta máquina. O servidor continua com `openai-compat`; só muda a URL.

## Instalar numa máquina nova

Pré-requisitos: o servidor ai-memory em Docker como em [ai-memory.md](ai-memory.md#3-o-servidor), o
`claude` logado na conta cuja cota vai pagar (`claude -p "oi"` responde), Python 3 e systemd de usuário.

1. **Atualize o ai-setup**: `cd ~/.ai-setup && git pull --ff-only`.
2. **Confira o gateway do Docker**: `ip -4 addr show docker0` precisa mostrar `172.17.0.1`. Se for outro,
   troque `172.17.0.1` no passo 4 e crie um drop-in para o serviço:
   `systemctl --user edit claude-bridge` com `[Service]` e `Environment=CLAUDE_BRIDGE_BIND=<ip>:49375`.
   **Com `ufw` ativo** (`systemctl is-active ufw`), libere a porta para a rede do Docker, senão o container
   espera 30 s e desiste (`llm-test --server` dá 502 `error sending request`):
   `sudo ufw allow in on docker0 to 172.17.0.1 port 49375 proto tcp comment 'claude-bridge (ai-memory)'`.
3. **Suba o bridge**:

   ```sh
   ~/.ai-setup/bin/claude-bridge install   # gera ~/.config/claude-bridge/token (600) e liga o serviço
   systemctl --user is-active claude-bridge                     # active
   loginctl enable-linger "$USER"   # opcional: o serviço sobe no boot, sem esperar você logar
   ```

4. **Aponte o ai-memory para ele**:

   ```sh
   sh ~/.ai-setup/apps/claude-bridge/usar-no-ai-memory.sh
   ```

   Ele guarda o `server.env` em `server.env.bak-antes-do-bridge`, troca três linhas e recria o container:

   ```sh
   AI_MEMORY_LLM_PROVIDER=openai-compat
   AI_MEMORY_LLM_BASE_URL=http://172.17.0.1:49375/v1
   LLM_API_KEY=<conteúdo de ~/.config/claude-bridge/token>
   ```

   `AI_MEMORY_LLM_MODEL` fica como estava: `haiku`, `sonnet` ou `opus` no nome escolhe o modelo do CLI
   (`anthropic/claude-haiku-5.5` → `haiku`). Um nome sem família (ex.: `z-ai/glm-5.3-flash`) passa como veio e o
   `claude` recusa: troque para `anthropic/claude-haiku-5.5`.

5. **Valide** com uma busca que passe pelo reranker:

   ```sh
   # numa sessão de agente, peça uma busca no ai-memory (memory_query passa pelo reranker;
   # o `ai-memory search` do CLI é só FTS e não serve de prova)
   journalctl --user -u claude-bridge -n 5 --no-pager          # uma linha "200 ... in=... out=..."
   docker logs --since 5m ai-memory 2>&1 | grep -iE 'reranker failed|provider error'   # vazio
   ```

   A consolidação roda quando uma sessão termina: confira o mesmo `docker logs` no dia seguinte.

**Voltar à OpenRouter**: `cp ~/.config/ai-memory/server.env.bak-antes-do-bridge ~/.config/ai-memory/server.env`,
recrie o container (`docker rm -f ai-memory` e o `docker run` de [ai-memory.md](ai-memory.md#3-o-servidor)) e
`systemctl --user disable --now claude-bridge`.

## Como funciona

- **Escuta em `172.17.0.1:49375`**, o gateway da rede `docker0`: o container alcança, a rede local não.
  Muda com `CLAUDE_BRIDGE_BIND`. O token no `Authorization` é obrigatório, porque qualquer container da
  máquina alcança esse endereço e gastaria a sua cota.
- **Cada chamada é um `claude -p --safe-mode`**: sem CLAUDE.md, hooks, MCP nem plugins, com
  `disableAllHooks` e `--tools ""`. Sem isso, os hooks do ai-memory capturariam a própria consolidação. O
  `--bare` não serve: desliga o OAuth e exige `ANTHROPIC_API_KEY`.
- **O prompt vai pela stdin**, porque a consolidação manda até ~100k tokens. As mensagens `system` viram
  `--system-prompt`.
- **No máximo 2 processos ao mesmo tempo** (`CLAUDE_BRIDGE_CONCURRENCY`), 300 s cada (`CLAUDE_BRIDGE_TIMEOUT`).
- **`response_format` vira `--json-schema`** e a resposta sai do `structured_output`. O ai-memory manda o
  schema só ali (não no prompt) e recusa campo desconhecido: sem isso, o Haiku respondia `score` no lugar
  de `relevance` e o reranker falhava com `error_class=serde`. O `$schema` do topo é retirado, porque o
  `claude` não conhece o metaschema 2020-12 e recusa a chamada inteira.
- Ignora `max_tokens`, `temperature` e `reasoning_effort`: o CLI não tem essas opções. `stream` é recusado,
  e o ai-memory nunca o pede.
- O journal guarda só modelo, duração e tokens, nunca o conteúdo: `journalctl --user -u claude-bridge`.

## O que custa

- **Gasta a cota da assinatura**, a mesma do Claude Code interativo. A consolidação é a parte pesada.
- **Cerca de 2,5 s por chamada** curta com Haiku; o reranker (até 30 candidatos) leva ~6 s, uma por busca.
  Medido em 2026-12: ~1 s é o processo subir, o resto é a API com 2 turnos (`--json-schema` vira ferramenta)
  e o thinking do Haiku, que o CLI não deixa desligar (`MAX_THINKING_TOKENS=0`, `alwaysThinkingEnabled` e
  `--effort low` não mudam nada). JSON em texto pouparia ~0,6 s sem a validação do CLI; um processo pré-aberto,
  ~1 s com código novo. Não compensou.
- Se o serviço parar, o ai-memory degrada em silêncio (reranker sem reordenar, consolidação por regra). O
  `doctor.sh` acusa o serviço parado; `docker logs ai-memory 2>&1 | grep -i 'provider error'` mostra as falhas.

## Testes

```sh
python3 -m unittest discover -s ~/.ai-setup/apps/claude-bridge/tests    # claude falso, não gasta cota
```
