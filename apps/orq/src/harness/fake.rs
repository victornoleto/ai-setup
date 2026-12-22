//! Harness de teste: nenhuma chamada real. As respostas vêm de um arquivo JSON (o `model` do papel, relativo à
//! fila) com uma lista por schema; cada chamada consome a próxima da lista daquele schema (a última se repete).
//!
//!   {"plan": [{"summary": "…", "questions": []}],
//!    "execute": [{"_sh": "echo oi > a.txt && git add -A && git commit -qm a", "status": "done", …}],
//!    "review": [{"verdict": "approved", …}], "vote": [{"option_id": "a", "rationale": "…"}]}
//!
//! `_sh` roda no repositório antes de responder; `_sleep` espera N segundos; `_stream` são linhas para o painel;
//! `_error` devolve esse erro (limit, transient, fatal…) em vez da resposta; `_cost` troca o custo (null = não
//! informado). Uma chave `papel:schema` ("voter:vote") vale só para aquele papel.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::{CallRequest, CallResult, Sink};
use crate::val::{arr, g, st};

pub fn schema_key(schema: &Value) -> &'static str {
    for k in arr(schema, "required") {
        match k.as_str() {
            Some("summary") => return "plan",
            Some("status") => return "execute",
            Some("verdict") => return "review",
            Some("option_id") => return "vote",
            Some("reply") => return "operator",
            Some("narrative") => return "summary",
            Some("diagnosis") => return "ask",
            Some("sufficient") => return "resolve",
            _ => {}
        }
    }
    "other"
}

pub struct FakeHarness {
    base_dir: PathBuf,
    /// Tudo o que foi pedido, em ordem: os testes conferem prompt, sessão e modo de cada chamada.
    pub calls: RefCell<Vec<CallRequest>>,
}

impl FakeHarness {
    pub fn new(base_dir: &Path) -> FakeHarness {
        FakeHarness { base_dir: base_dir.to_path_buf(), calls: RefCell::new(Vec::new()) }
    }

    pub async fn call(&self, req: &CallRequest, sink: &Sink<'_>) -> CallResult {
        self.calls.borrow_mut().push(req.clone());
        if let Some(sid) = &req.session_id {
            (sink.on_session)(sid);
        }
        // "summary" serve ao resumo final e ao narrador: o nome da chamada separa os dois
        let key = if req.role.name == "narrator" { "narrate" } else { schema_key(&req.schema) };
        let script: Value = std::fs::read_to_string(self.base_dir.join(&req.role.model))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let scoped = format!("{}:{key}", req.role.name);
        let counter_key = if script.get(&scoped).is_some() { scoped.as_str() } else { key };
        // contador persistido ao lado das chamadas: sobrevive a um `resume`
        let counter = req.calls_dir.parent().and_then(Path::parent).unwrap_or(&req.calls_dir).join("fake-counts.json");
        let mut counts: Map<String, Value> =
            std::fs::read_to_string(&counter).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let i = counts.get(counter_key).and_then(Value::as_u64).unwrap_or(0) as usize;
        counts.insert(counter_key.to_string(), json!(i + 1));
        let _ = counter.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&counter, Value::Object(counts).to_string());
        let mut seq: Vec<Value> = arr(&script, counter_key).to_vec();
        if seq.is_empty() && matches!(key, "summary" | "narrate") {
            // resposta padrão, para não exigir no script de todo teste
            seq = vec![json!({"narrative": format!("(fake) {}", if key == "narrate" { "resumo da tarefa" } else { "resumo da execução" })})];
        }
        let Some(resp) = seq.get(i.min(seq.len().saturating_sub(1))).and_then(Value::as_object).cloned() else {
            return CallResult::fail("fatal", format!("fake: sem resposta para {counter_key}"));
        };
        let resp = Value::Object(resp);
        match resp.get("_stream") {
            Some(lines) => lines.as_array().into_iter().flatten().for_each(|l| sink.lines(&[l.as_str().unwrap_or("").to_string()], req.thinking)),
            None => sink.lines(&[format!("(fake) {} {}", req.role.name, req.name)], req.thinking),
        }
        if let Some(secs) = g(&resp, "_sleep").as_f64().filter(|s| *s > 0.0) {
            tokio::time::sleep(Duration::from_secs_f64(secs)).await;
        }
        let sh = st(&resp, "_sh");
        if !sh.is_empty() {
            let _ = tokio::process::Command::new("sh")
                .args(["-c", sh])
                .current_dir(&req.cwd)
                .envs(req.env.iter().map(|(k, v)| (k, v)))
                .stdin(std::process::Stdio::null())
                .output()
                .await;
        }
        let output: Map<String, Value> =
            resp.as_object().into_iter().flatten().filter(|(k, _)| !k.starts_with('_')).map(|(k, v)| (k.clone(), v.clone())).collect();
        let _ = std::fs::create_dir_all(&req.calls_dir);
        let _ = std::fs::write(req.calls_dir.join(format!("{}.json", req.name)), Value::Object(output.clone()).to_string());
        let cost = match resp.get("_cost") {
            Some(v) => v.as_f64(),
            None => Some(0.01),
        };
        let error = st(&resp, "_error");
        if !error.is_empty() {
            let message = Some(st(&resp, "_message")).filter(|m| !m.is_empty()).unwrap_or(error);
            let session_id = g(&resp, "_session").as_str().map(str::to_string);
            return CallResult { cost: resp.get("_cost").and_then(Value::as_f64), session_id, ..CallResult::fail(error, message) };
        }
        let session_id = req.session_id.clone().or_else(|| Some(crate::engine::new_uuid()));
        CallResult { output: Some(Value::Object(output)), session_id, cost, ..Default::default() }
    }
}
