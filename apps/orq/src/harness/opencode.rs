//! OpenCode: `opencode run --format json`. Qualquer provedor do opencode, inclusive OpenRouter
//! (`model = "openrouter/<modelo>"`). Sem flag de schema: o formato vai no prompt, o JSON sai do último bloco da
//! resposta e é validado contra o schema (inválido → o motor pede de novo uma vez, na mesma sessão).
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::process::run_process;
use super::{CallRequest, CallResult, Sink, classify, clip, lines_of, sandboxed, tool_line};
use crate::val::{g, num, st, truthy};

static BLOCK_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```(?:json)?\s*(\{.*?\})\s*```").unwrap());
static FINAL_JSON_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```(?:json)?\s*\{.*?(```|$)").unwrap());

/// O que os harnesses sem flag de schema acrescentam ao prompt.
pub fn schema_note(schema: &Value) -> String {
    let pretty = serde_json::to_string_pretty(schema).unwrap_or_default();
    format!(
        "\n\n## Formato da resposta final (obrigatório)\n\nTermine a resposta com **um único** bloco ```json válido por \
         este JSON Schema, sem texto depois dele:\n\n```json\n{pretty}\n```\n"
    )
}

pub fn argv(req: &CallRequest, prompt: &str) -> Vec<String> {
    let own = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut out = own(&["opencode", "run", "--format", "json", "-m", &req.role.model, "--dir", &req.cwd.to_string_lossy()]);
    if !matches!(req.role.effort.as_str(), "" | "default" | "-") {
        out.extend(own(&["--variant", &req.role.effort]));
    }
    out.extend(if req.read_only { own(&["--agent", "plan"]) } else { own(&["--auto"]) });
    if let Some(sid) = req.session_id.as_deref().filter(|_| req.resume) {
        out.extend(own(&["-s", sid]));
    }
    out.extend(own(&["--", prompt]));
    out
}

pub async fn call(req: &CallRequest, sink: &Sink<'_>) -> CallResult {
    let prompt = format!("{}{}", req.prompt, schema_note(&req.schema));
    let mut sid = req.session_id.clone().filter(|_| req.resume);
    let mut texts: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut cost: Option<f64> = None;
    let mut on_json = |ev: &Value| {
        if let Some(id) = ev.get("sessionID").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            sid = Some(id.to_string());
        }
        if let Some(id) = &sid {
            (sink.on_session)(id);
        }
        let part = g(ev, "part");
        match st(ev, "type") {
            "text" => texts.push(st(part, "text").to_string()),
            "step_finish" => {
                if let Some(c) = num(g(part, "cost")) {
                    cost = Some(cost.unwrap_or(0.0) + c);
                }
            }
            "error" => {
                let err = g(ev, "error");
                let data = g(err, "data");
                let msg = [st(data, "message"), st(err, "name"), "erro"].into_iter().find(|m| !m.is_empty()).unwrap_or("erro");
                errors.push(format!(
                    "{msg}{}{}",
                    if truthy(g(data, "isRetryable")) { " (transient)" } else { "" },
                    if g(data, "statusCode").as_i64() == Some(429) { " rate limit" } else { "" }
                ));
            }
            _ => {}
        }
        for line in render_event(ev, req.thinking) {
            (sink.on_line)(&line);
        }
    };
    let raw = req.calls_dir.join(format!("{}.stream.jsonl", req.name));
    let exit = run_process(&sandboxed(argv(req, &prompt), req.sandbox), None, &req.cwd, &req.env, req.timeout, &raw,
                           req.children_dir.as_deref(), &mut on_json).await;
    if exit.timed_out {
        return CallResult { session_id: sid, cost, ..CallResult::fail("timeout", "timeout") };
    }
    let last = texts.last().cloned().unwrap_or_default();
    let out = extract_json(&last);
    let valid = out.as_ref().is_some_and(|o| is_valid(o, &req.schema));
    let _ = std::fs::write(req.calls_dir.join(format!("{}.json", req.name)),
                           json!({"session_id": sid, "output": out, "valid": valid}).to_string());
    if errors.is_empty() && valid {
        return CallResult { output: out, session_id: sid, cost, ..Default::default() };
    }
    if !errors.is_empty() {
        let text = format!("{} {}", errors.join(" "), exit.stderr);
        let kind = classify(&text).unwrap_or(if text.contains("(transient)") { "transient" } else { "fatal" });
        return CallResult { session_id: sid, cost, ..CallResult::fail(kind, crate::val::clip(&text, 300)) };
    }
    let shown = if last.is_empty() { format!("resposta sem JSON válido (saída {})", exit.code) } else { last };
    CallResult { session_id: sid, cost, ..CallResult::fail("no_output", crate::val::clip(&shown, 300)) }
}

pub fn is_valid(out: &Value, schema: &Value) -> bool {
    jsonschema::validator_for(schema).is_ok_and(|v| v.is_valid(out))
}

/// O último bloco ```json; sem bloco, o último objeto {...} que for JSON válido.
pub fn extract_json(text: &str) -> Option<Value> {
    let parse = |c: &str| serde_json::from_str::<Value>(c).ok().filter(Value::is_object);
    let blocks: Vec<&str> = BLOCK_RE.captures_iter(text).filter_map(|c| c.get(1).map(|m| m.as_str())).collect();
    if !blocks.is_empty() {
        return blocks.into_iter().rev().find_map(parse);
    }
    let end = text.rfind('}')?;
    text.match_indices('{').map(|(i, _)| i).filter(|i| end > *i).find_map(|i| parse(&text[i..=end]))
}

/// O texto de uma mensagem sem o JSON final (que não vai ao painel).
pub fn without_final_json(text: &str) -> Vec<String> {
    let text = FINAL_JSON_RE.replace_all(text, "");
    let text = text.trim();
    if text.starts_with('{') && extract_json(text).is_some() { Vec::new() } else { lines_of(text) }
}

pub fn render_event(ev: &Value, thinking: bool) -> Vec<String> {
    let part = g(ev, "part");
    match st(ev, "type") {
        "text" => without_final_json(st(part, "text")),
        "tool_use" => {
            let state = g(part, "state");
            let tool = st(part, "tool");
            let name = match tool {
                "bash" => "Bash",
                "read" => "Read",
                "write" => "Write",
                "edit" => "Edit",
                "grep" => "Grep",
                "glob" => "Glob",
                "task" => "Task",
                other => other,
            };
            let mut out: Vec<String> = tool_line(name, g(state, "input")).map(|l| format!("› {l}")).into_iter().collect();
            let exit_code = g(g(state, "metadata"), "exit");
            if st(state, "status") == "error" || !(exit_code.is_null() || exit_code.as_i64() == Some(0)) {
                let body = state.get("error").filter(|e| truthy(e)).unwrap_or_else(|| g(state, "output"));
                out.push(format!("✗ {}", clip(body, 200)));
            }
            out
        }
        "reasoning" if thinking => vec![format!("(pensando) {}", clip(g(part, "text"), 300))],
        "error" => vec![format!("✗ {}", clip(g(g(g(ev, "error"), "data"), "message"), 200))],
        _ => Vec::new(),
    }
}
