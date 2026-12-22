//! Claude Code: `claude -p --output-format stream-json --json-schema`, conta por CLAUDE_CONFIG_DIR.
use serde_json::{Value, json};

use super::process::run_process;
use super::{Beat, CallRequest, CallResult, Sink, classify, clip, lines_of, sandboxed, tool_line};
use crate::val::{arr, g, st, truthy};

/// Settings só da fila: nega subagent em background (`orq _hook no-background-agent`, em cli.rs) e não conecta os
/// conectores do claude.ai, que nenhuma tarefa usa e cuja instrução ocupa o contexto de toda chamada.
fn settings() -> String {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "orq".into());
    json!({"disableClaudeAiConnectors": true, "hooks": {"PreToolUse": [{"matcher": "Agent|Task", "hooks": [
        {"type": "command", "command": format!("\"{exe}\" _hook no-background-agent")}]}]}})
    .to_string()
}

pub fn argv(req: &CallRequest) -> Vec<String> {
    let mut out: Vec<String> = vec!["claude".into(), "-p".into()];
    if req.read_only {
        out.extend(["--permission-mode".to_string(), "plan".to_string()]);
    } else {
        out.push("--dangerously-skip-permissions".into());
    }
    if let Some(sid) = &req.session_id {
        out.extend([if req.resume { "--resume" } else { "--session-id" }.to_string(), sid.clone()]);
    }
    out.extend(
        ["--model", &req.role.model, "--effort", &req.role.effort, "-n", &format!("orq:{}", req.name), "--output-format",
         "stream-json", "--verbose", "--settings", &settings(), "--json-schema", &req.schema.to_string()]
        .map(String::from),
    );
    out
}

/// Sem isto o texto do raciocínio chega vazio. A opção existe na CLI (2.1.355), mas fora do `--help`: ver `call`.
const THINKING_FLAG: &str = "--thinking-display";

fn shows_thinking(role: &str) -> bool {
    matches!(role, "planner" | "executor" | "reviewer") // os papéis que aparecem na coluna "Ao vivo"
}

pub async fn call(req: &CallRequest, sink: &Sink<'_>) -> CallResult {
    let mut env = req.env.clone();
    if let Some(dir) = &req.account_dir {
        env.push(("CLAUDE_CONFIG_DIR".into(), dir.clone()));
    }
    let mut result = Value::Null;
    let mut on_json = |ev: &Value| {
        if let Some(sid) = ev.get("session_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            (sink.on_session)(sid);
        }
        if st(ev, "type") == "result" {
            result = ev.clone();
        }
        for line in render_event(ev, req.thinking) {
            (sink.on_line)(&line);
        }
        beats(ev).into_iter().for_each(sink.on_beat);
    };
    let raw = req.calls_dir.join(format!("{}.stream.jsonl", req.name));
    let mut args = argv(req);
    if shows_thinking(&req.role.name) {
        args.extend([THINKING_FLAG, "summarized"].map(String::from));
    }
    let mut exit = run_process(&sandboxed(args.clone(), req.sandbox), Some(&req.prompt), &req.cwd, &env, req.timeout, &raw,
                               req.children_dir.as_deref(), &mut on_json).await;
    if exit.code != 0 && !exit.timed_out && exit.stderr.contains(THINKING_FLAG) {
        // versão da CLI sem a opção: recusa antes de chamar o modelo; repete sem ela
        args.truncate(args.len() - 2);
        exit = run_process(&sandboxed(args, req.sandbox), Some(&req.prompt), &req.cwd, &env, req.timeout, &raw,
                           req.children_dir.as_deref(), &mut on_json).await;
    }
    let shown = if result.is_null() { json!({}) } else { result.clone() };
    let _ = std::fs::write(req.calls_dir.join(format!("{}.json", req.name)), shown.to_string());
    let cost = result.get("total_cost_usd").and_then(Value::as_f64);
    if exit.timed_out {
        return CallResult { cost, ..CallResult::fail("timeout", "timeout") };
    }
    let sid = result.get("session_id").and_then(Value::as_str).map(str::to_string).or_else(|| req.session_id.clone());
    let killed = result.pointer("/subagent_stats/killed/system").and_then(Value::as_i64).unwrap_or(0);
    if killed > 0 {
        // o claude -p matou subagent em background ao encerrar: a saída fala de um trabalho que se perdeu
        let message = format!("{killed} subagent(s) em background encerrado(s) sem terminar, ao fim da sessão");
        return CallResult { session_id: sid, cost, ..CallResult::fail("background_killed", message) };
    }
    let is_error = g(&result, "is_error");
    let structured = result.get("structured_output").filter(|v| !v.is_null());
    if let (0, Some(false), Some(output)) = (exit.code, is_error.as_bool(), structured) {
        return CallResult { output: Some(output.clone()), session_id: sid, cost, ..Default::default() };
    }
    let text = format!("{} {}", st(&result, "result"), exit.stderr);
    if exit.code == 0 && !result.is_null() && structured.is_none() && !truthy(is_error) {
        return CallResult { session_id: sid, cost, ..CallResult::fail("no_output", crate::val::clip(&text, 300)) };
    }
    // Só o erro do CLI classifica: com is_error falso, `result` é texto do modelo (pode falar de "rate limit").
    let kind = classify(if truthy(is_error) || result.is_null() { &text } else { &exit.stderr }).unwrap_or("fatal");
    let message = Some(crate::val::clip(&text, 300)).filter(|m| !m.is_empty()).unwrap_or_else(|| format!("saída {}", exit.code));
    CallResult { session_id: sid.filter(|_| !result.is_null()), cost, ..CallResult::fail(kind, message) }
}

/// Evento do stream-json → o que o agente fez, com o texto inteiro.
pub fn beats(e: &Value) -> Vec<Beat> {
    let content = arr(g(e, "message"), "content");
    match st(e, "type") {
        "assistant" => content.iter().filter_map(|c| match st(c, "type") {
            "text" => Some(st(c, "text").trim()).filter(|t| !t.is_empty()).map(|t| Beat::Say(t.into())),
            "thinking" => Some(st(c, "thinking").trim()).filter(|t| !t.is_empty()).map(|t| Beat::Think(t.into())),
            "tool_use" if st(c, "name") == "StructuredOutput" => {
                Some(Beat::Act { tool: "StructuredOutput".into(), target: String::new(), note: String::new(), id: st(c, "id").into() })
            }
            "tool_use" => match Beat::from_line(&format!("› {}", tool_line(st(c, "name"), g(c, "input"))?)) {
                Some(Beat::Act { tool, target, .. }) => Some(Beat::Act { tool, target, note: st(g(c, "input"), "description").into(), id: st(c, "id").into() }),
                other => other,
            },
            _ => None,
        }).collect(),
        "user" => content.iter().filter(|c| st(c, "type") == "tool_result")
            .map(|c| {
                let id = st(c, "tool_use_id").to_string();
                if truthy(g(c, "is_error")) { Beat::Fail(id) } else { Beat::Done(id) }
            }).collect(),
        _ => Vec::new(),
    }
}

/// Evento do stream-json → linhas legíveis (texto do modelo, ferramentas, erros de ferramenta).
pub fn render_event(e: &Value, thinking: bool) -> Vec<String> {
    let mut out = Vec::new();
    let msg = g(e, "message"); // objeto em assistant/user; texto em alguns system (permission_denied)
    let content = arr(msg, "content");
    match st(e, "type") {
        "assistant" => {
            for c in content {
                match st(c, "type") {
                    "text" => out.extend(lines_of(st(c, "text"))),
                    "tool_use" => out.extend(tool_line(st(c, "name"), g(c, "input")).map(|l| format!("› {l}"))),
                    "thinking" if thinking => out.push(format!("(pensando) {}", clip(g(c, "thinking"), 300))),
                    _ => {}
                }
            }
        }
        "user" => {
            for c in content.iter().filter(|c| st(c, "type") == "tool_result" && truthy(g(c, "is_error"))) {
                let body = match g(c, "content") {
                    Value::Array(parts) => parts.iter().map(|x| st(x, "text")).collect::<Vec<_>>().join(" "),
                    other => clip(other, usize::MAX),
                };
                out.push(format!("✗ {}", crate::val::clip(&body, 200)));
            }
        }
        "system" if st(e, "subtype") == "permission_denied" && msg.is_string() => {
            out.push(format!("✗ {}", crate::val::clip(&format!("permission_denied: {}", st(e, "message")), 200)));
        }
        _ => {}
    }
    out
}
