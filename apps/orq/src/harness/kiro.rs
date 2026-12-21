//! Kiro CLI: `kiro-cli chat --no-interactive --output-format stream-json` (eventos ACP em JSON Lines), prompt pelo
//! stdin. Sem flag de schema: o formato vai no prompt e o JSON sai do `finalText` do `runFinished`, validado como
//! no opencode (inválido → o motor pede de novo uma vez, na mesma sessão). Sessão pelo `sessionId` dos eventos,
//! retomada com `--resume-id`. Só leitura: só as ferramentas de leitura ficam confiáveis; as outras falham sem
//! travar a chamada. O gasto vem em créditos do Kiro, não em US$: aparece no painel e em calls/NAME.json, e o
//! CallResult fica sem custo.
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::opencode::{extract_json, is_valid, schema_note, without_final_json};
use super::process::run_process;
use super::{CallRequest, CallResult, Sink, classify, sandboxed, tool_line};
use crate::val::{arr, clip, g, num, st, truthy};

/// Ferramentas de leitura do motor v3 (nomes do `usedTools` e do pacote do KAS); nome que não existe é ignorado.
const READ_TOOLS: &str = "read_file,fs_read,grep_search,file_search,list_directory,grep,glob";
static THROTTLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)throttl|too many requests|insufficient credits|out of credits").unwrap());

pub fn argv(req: &CallRequest) -> Vec<String> {
    let own = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut out = own(&["kiro-cli", "chat", "--no-interactive", "--output-format", "stream-json", "--model", &req.role.model]);
    if !matches!(req.role.effort.as_str(), "" | "default" | "-") {
        out.extend(own(&["--effort", &req.role.effort]));
    }
    out.push(if req.read_only { format!("--trust-tools={READ_TOOLS}") } else { "--trust-all-tools".into() });
    if let Some(sid) = req.session_id.as_deref().filter(|_| req.resume) {
        out.extend(own(&["--resume-id", sid]));
    }
    out
}

pub async fn call(req: &CallRequest, sink: &Sink<'_>) -> CallResult {
    let prompt = format!("{}{}", req.prompt, schema_note(&req.schema));
    let mut sid = req.session_id.clone().filter(|_| req.resume);
    let mut last: Option<String> = None;
    let mut errors: Vec<String> = Vec::new();
    let mut view = Stream::default();
    let mut on_json = |ev: &Value| {
        let data = g(ev, "data");
        if let Some(id) = data.get("sessionId").and_then(Value::as_str).filter(|id| !id.is_empty() && Some(*id) != sid.as_deref()) {
            sid = Some(id.to_string());
            (sink.on_session)(id);
        }
        match st(ev, "type") {
            "runFinished" => {
                last = Some(if truthy(g(data, "finalTextTruncated")) { view.message.clone() } else { st(data, "finalText").to_string() });
            }
            "runError" => errors.push(st(data, "message").to_string()),
            _ => {}
        }
        for line in view.render(ev, req.thinking) {
            (sink.on_line)(&line);
        }
    };
    let raw = req.calls_dir.join(format!("{}.stream.jsonl", req.name));
    let exit = run_process(&sandboxed(argv(req), req.sandbox), Some(&prompt), &req.cwd, &req.env, req.timeout, &raw,
                           req.children_dir.as_deref(), &mut on_json).await;
    if exit.timed_out {
        return CallResult { session_id: sid, ..CallResult::fail("timeout", "timeout") };
    }
    let last = last.unwrap_or_default();
    let out = extract_json(&last);
    let valid = out.as_ref().is_some_and(|o| is_valid(o, &req.schema));
    let credits = (view.credits * 10000.0).round() / 10000.0;
    let _ = std::fs::write(req.calls_dir.join(format!("{}.json", req.name)),
                           json!({"session_id": sid, "output": out, "valid": valid, "credits": credits}).to_string());
    if exit.code == 0 && errors.is_empty() && valid {
        return CallResult { output: out, session_id: sid, ..Default::default() };
    }
    if exit.code != 0 || !errors.is_empty() {
        // O stderr do kiro-cli é quase todo log [INFO]: só o resto entra na mensagem e na classificação.
        let rest: Vec<&str> = exit.stderr.lines().filter(|l| !l.starts_with("[INFO]") && !l.contains("ExperimentalWarning")).collect();
        let text = format!("{} {}", errors.join(" "), rest.join(" "));
        let message = Some(clip(&text, 300)).filter(|m| !m.is_empty()).unwrap_or_else(|| format!("saída {}", exit.code));
        return CallResult { session_id: sid, ..CallResult::fail(error_kind(&text), message) };
    }
    let shown = if last.is_empty() { "resposta sem JSON válido".to_string() } else { last };
    CallResult { session_id: sid, ..CallResult::fail("no_output", clip(&shown, 300)) }
}

pub fn error_kind(text: &str) -> &'static str {
    classify(text).unwrap_or(if THROTTLE_RE.is_match(text) { "limit" } else { "fatal" })
}

fn text_of(content: &Value) -> String {
    match content {
        Value::Object(map) => map.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
        Value::Array(parts) => parts.iter().filter(|c| c.is_object()).map(|c| text_of(g(c, "content"))).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Chunk {
    Msg,
    Thought,
}

/// O Kiro manda mensagem e raciocínio em fatias: junta as fatias e solta o bloco inteiro no próximo evento de
/// outro tipo. `message` guarda a última mensagem, reserva para quando o `finalText` vier cortado.
#[derive(Default)]
pub struct Stream {
    kind: Option<Chunk>,
    buf: String,
    pub message: String,
    pub credits: f64,
}

impl Stream {
    pub fn render(&mut self, ev: &Value, thinking: bool) -> Vec<String> {
        let data = g(ev, "data");
        let update = g(data, "update");
        let session_update = st(update, "sessionUpdate");
        let kiro = g(g(update, "_meta"), "kiro");
        let chunk = match session_update {
            "agent_message_chunk" => Some(Chunk::Msg),
            "agent_thought_chunk" => Some(Chunk::Thought),
            _ => None,
        };
        if let Some(chunk) = chunk {
            let out = if self.kind.is_some_and(|k| k != chunk) { self.flush(thinking) } else { Vec::new() };
            if self.kind != Some(chunk) {
                self.kind = Some(chunk);
                self.buf.clear();
                if chunk == Chunk::Msg {
                    self.message.clear();
                }
            }
            let text = text_of(g(update, "content"));
            self.buf += &text;
            if chunk == Chunk::Msg {
                self.message += &text;
            }
            return out;
        }
        // Contexto, hooks e foco chegam no meio da mensagem: só ferramenta, fim de turno e fim da execução fecham
        // o bloco.
        let turn_end = st(kiro, "kind") == "turn_completion";
        let run_end = matches!(st(ev, "type"), "runFinished" | "runError");
        if !matches!(session_update, "tool_call" | "tool_call_update") && !turn_end && !run_end {
            return Vec::new();
        }
        let mut out = self.flush(thinking);
        if session_update == "tool_call" {
            let name = match st(update, "kind") {
                "execute" => "Bash",
                "read" => "Read",
                "edit" => "Edit",
                "search" => "Grep",
                "fetch" => "WebFetch",
                _ => Some(st(update, "title")).filter(|t| !t.is_empty()).unwrap_or("tool"),
            };
            out.extend(tool_line(name, g(update, "rawInput")).map(|l| format!("› {l}")));
        } else if session_update == "tool_call_update" && st(update, "status") == "failed" {
            let body = [text_of(g(update, "content")), st(update, "title").to_string(), "falhou".to_string()]
                .into_iter()
                .find(|b| !b.is_empty())
                .unwrap_or_default();
            out.push(format!("✗ {}", clip(&body, 200)));
        } else if turn_end {
            let used: f64 = arr(kiro, "promptTurnSummaries").iter().map(|s| num(g(s, "usage")).unwrap_or(0.0)).sum();
            self.credits += used;
            if used != 0.0 {
                out.push(format!("· {used:.2} créditos").replace('.', ","));
            }
        } else if st(ev, "type") == "runError" {
            out.push(format!("✗ {}", clip(st(data, "message"), 200)));
        }
        out
    }

    fn flush(&mut self, thinking: bool) -> Vec<String> {
        let (kind, text) = (self.kind.take(), std::mem::take(&mut self.buf));
        match kind {
            Some(Chunk::Thought) if thinking && !text.trim().is_empty() => vec![format!("(pensando) {}", clip(&text, 300))],
            Some(Chunk::Msg) => without_final_json(&text),
            _ => Vec::new(),
        }
    }
}
