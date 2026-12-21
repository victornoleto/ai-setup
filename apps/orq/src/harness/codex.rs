//! Codex CLI: `codex exec --json --output-schema`, sessão pelo thread_id do evento thread.started.
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::process::run_process;
use super::{CallRequest, CallResult, Sink, classify, clip, lines_of, sandboxed, tool_line};
use crate::val::{arr, g, st};

static SHELL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/bin/(ba)?sh -lc ").unwrap());

pub fn argv(req: &CallRequest, schema_file: &str) -> Vec<String> {
    let own = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let effort = format!("model_reasoning_effort={}", req.role.effort);
    let common = own(&["--json", "--output-schema", schema_file, "-m", &req.role.model, "-c", &effort, "--skip-git-repo-check"]);
    let bypass = own(&["--dangerously-bypass-approvals-and-sandbox"]);
    let mut out = own(&["codex", "exec"]);
    if req.resume {
        // `exec resume` não aceita -s: sobrescreva a política pela configuração.
        let access = if req.read_only { own(&["-c", "sandbox_mode=\"read-only\"", "-c", "approval_policy=\"never\""]) } else { bypass };
        out.push("resume".into());
        out.extend(common);
        out.extend(access);
        out.extend([req.session_id.clone().unwrap_or_default(), "-".to_string()]);
    } else {
        out.extend(common);
        out.extend(if req.read_only { own(&["-s", "read-only"]) } else { bypass });
        out.extend(own(&["-C", &req.cwd.to_string_lossy(), "-"]));
    }
    out
}

pub async fn call(req: &CallRequest, sink: &Sink<'_>) -> CallResult {
    let schema_file = req.calls_dir.join(format!("{}.schema.json", req.name));
    let _ = std::fs::create_dir_all(&req.calls_dir);
    let _ = std::fs::write(&schema_file, req.schema.to_string());
    let mut sid = req.session_id.clone().filter(|_| req.resume);
    let mut last_msg: Option<String> = None;
    let mut errors: Vec<String> = Vec::new();
    let mut on_json = |ev: &Value| {
        match st(ev, "type") {
            "thread.started" => {
                if let Some(id) = ev.get("thread_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    sid = Some(id.to_string());
                }
                if let Some(id) = &sid {
                    (sink.on_session)(id);
                }
            }
            "error" => errors.push(st(ev, "message").to_string()),
            "turn.failed" => errors.push(match g(ev, "error") {
                Value::Object(err) => err.get("message").and_then(Value::as_str).unwrap_or("").to_string(),
                other => clip(other, usize::MAX),
            }),
            "item.completed" if st(g(ev, "item"), "type") == "agent_message" => {
                last_msg = Some(st(g(ev, "item"), "text").to_string());
            }
            _ => {}
        }
        for line in render_event(ev, req.thinking) {
            (sink.on_line)(&line);
        }
    };
    let raw = req.calls_dir.join(format!("{}.stream.jsonl", req.name));
    let exit = run_process(&sandboxed(argv(req, &schema_file.to_string_lossy()), req.sandbox), Some(&req.prompt), &req.cwd,
                           &req.env, req.timeout, &raw, req.children_dir.as_deref(), &mut on_json).await;
    if exit.timed_out {
        return CallResult { session_id: sid, ..CallResult::fail("timeout", "timeout") };
    }
    let out = parse_json(last_msg.as_deref());
    let _ = std::fs::write(req.calls_dir.join(format!("{}.json", req.name)), json!({"session_id": sid, "output": out}).to_string());
    if let (0, Some(output)) = (exit.code, &out) {
        return CallResult { output: Some(output.clone()), session_id: sid, ..Default::default() };
    }
    if exit.code == 0 && errors.is_empty() {
        let shown = last_msg.filter(|m| !m.is_empty()).unwrap_or_else(|| "resposta vazia".into());
        return CallResult { session_id: sid, ..CallResult::fail("no_output", crate::val::clip(&shown, 300)) };
    }
    let text = format!("{} {}", errors.join(" "), exit.stderr);
    let message = Some(crate::val::clip(&text, 300)).filter(|m| !m.is_empty()).unwrap_or_else(|| format!("saída {}", exit.code));
    CallResult { session_id: sid, ..CallResult::fail(classify(&text).unwrap_or("fatal"), message) }
}

pub fn parse_json(text: Option<&str>) -> Option<Value> {
    serde_json::from_str::<Value>(text?).ok().filter(Value::is_object)
}

pub fn render_event(ev: &Value, thinking: bool) -> Vec<String> {
    let (t, item) = (st(ev, "type"), g(ev, "item"));
    let it = st(item, "type");
    if t == "item.started" && it == "command_execution" {
        let cmd = SHELL_RE.replace(st(item, "command"), "");
        let cmd = cmd.trim_matches(|c| c == '\'' || c == '"');
        return tool_line("Bash", &json!({"command": cmd})).map(|l| format!("› {l}")).into_iter().collect();
    }
    if t != "item.completed" {
        if t == "error" || t == "turn.failed" {
            let error = g(ev, "error"); // objeto {message} ou, em algumas versões, o texto direto
            let msg = ev.get("message").filter(|m| crate::val::truthy(m)).unwrap_or_else(|| if error.is_string() { error } else { g(error, "message") });
            return vec![format!("✗ {}", clip(msg, 200))];
        }
        return Vec::new();
    }
    match it {
        "agent_message" => {
            let text = st(item, "text");
            if parse_json(Some(text)).is_some() { Vec::new() } else { lines_of(text) }
        }
        "command_execution" if !matches!(g(item, "exit_code"), Value::Null) && g(item, "exit_code").as_i64() != Some(0) => {
            vec![format!("✗ exit {}: {}", g(item, "exit_code"), clip(g(item, "aggregated_output"), 200))]
        }
        "file_change" => arr(item, "changes").iter().map(|c| format!("› Edit {}", st(c, "path"))).collect(),
        "mcp_tool_call" => vec![format!("› {}.{}", st(item, "server"), st(item, "tool"))],
        "web_search" => vec![format!("› busca: {}", st(item, "query"))],
        "reasoning" if thinking => vec![format!("(pensando) {}", clip(g(item, "text"), 300))],
        _ => Vec::new(),
    }
}
