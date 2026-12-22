//! O que o painel mostra e não depende do terminal: pergunta aberta, etapas da tarefa e tempo por ferramenta.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

use chrono::{DateTime, Local, TimeZone};
use regex::Regex;
use serde_json::Value;

use crate::journal::{Step, call_kind, flow, mark, step_label, steps};
use crate::val::{g, num, st, truthy};
use crate::view::{fmt_dur, fmt_hms, phase_label};

static BUILD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bng (build|test)\b|vitest|\bnpm\b|\bnpx\b|\bmake\b|pytest|cargo|verify\.sh").unwrap());
static COUNCIL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(vote|tiebreak)-|-\d+(-b)?$|-b$").unwrap());

/// Uma linha do painel antes do estilo: o texto e o peso dela.
#[derive(Debug, Clone, PartialEq)]
pub enum Weight {
    Strong,
    Normal,
    Faint,
}

pub fn ask_kind(kind: &str) -> &str {
    match kind {
        "council" => "decisão sem unanimidade",
        "blocked" => "bloqueada",
        "failed" => "falhou",
        "plans" => "planos para aprovar",
        "draft" => "rascunho falhou",
        other => other,
    }
}

/// O bloco da pergunta aberta: opções numeradas, a recomendada marcada por símbolo e palavra.
pub fn ask_lines(ask: &Value) -> Vec<(String, Weight)> {
    let mut out = vec![(st(ask, "question").to_string(), Weight::Strong)];
    if truthy(g(ask, "diagnosis")) {
        out.push((format!("Por quê: {}", st(ask, "diagnosis")), Weight::Normal));
    }
    let options = g(ask, "options").as_array().cloned().unwrap_or_default();
    for (i, o) in options.iter().enumerate() {
        let rec = st(o, "id") == st(ask, "recommended") && !st(o, "id").is_empty();
        let text = format!(" {}  {}{}", i + 1, st(o, "label"), if rec { "  ★ recomendada" } else { "" });
        out.push((text, if rec { Weight::Strong } else { Weight::Normal }));
    }
    if truthy(g(ask, "reply")) {
        out.push((format!("operador: {}", st(ask, "reply")), Weight::Normal));
    }
    let mut foot = match options.len() {
        0 => "i escreve a resposta".to_string(),
        1 => "1 responde · i escreve outra resposta".to_string(),
        n => format!("1–{n} responde · i escreve outra resposta"),
    };
    if let Some(deadline) = num(g(ask, "deadline")) {
        let at = Local.timestamp_opt(deadline as i64, 0).single().map_or(String::new(), |d| d.format("%H:%M").to_string());
        foot += &format!(" · segue sozinha com a recomendada às {at}");
    }
    out.push((foot, Weight::Faint));
    out
}

fn tool_category(name: &str, input: &Value) -> String {
    match name {
        "Bash" => {
            let cmd = st(input, "command");
            if cmd.contains("playwright") {
                "playwright"
            } else if BUILD_RE.is_match(cmd) {
                "build/test"
            } else {
                "outros comandos"
            }
        }
        "Read" | "Write" | "Edit" | "MultiEdit" | "Grep" | "Glob" | "NotebookEdit" => "leitura/edição",
        "Agent" | "Task" => "subagente",
        other => other,
    }
    .to_string()
}

pub type SplitCache = HashMap<PathBuf, (SystemTime, Vec<(String, i64)>)>;

/// Segundos por ferramenta numa chamada do claude, pelo `timestamp` de cada tool_use e do tool_result; "modelo"
/// é o resto (gerando). Sem arquivo ou sem timestamp (codex, opencode): vazio.
pub fn tool_split(path: &Path, cache: &mut SplitCache) -> Vec<(String, i64)> {
    let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else { return Vec::new() };
    if let Some((at, hit)) = cache.get(path)
        && *at == modified
    {
        return hit.clone();
    }
    let mut pending: HashMap<String, (f64, String)> = HashMap::new();
    let mut tools: Vec<(String, f64)> = Vec::new();
    let (mut first, mut last) = (None, 0.0);
    for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
        let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
        let Ok(ts) = DateTime::parse_from_rfc3339(st(&e, "timestamp")) else { continue };
        let ts = ts.timestamp_millis() as f64 / 1000.0;
        first.get_or_insert(ts);
        last = ts;
        for c in g(g(&e, "message"), "content").as_array().into_iter().flatten() {
            match st(c, "type") {
                "tool_use" => {
                    pending.insert(st(c, "id").to_string(), (ts, tool_category(st(c, "name"), g(c, "input"))));
                }
                "tool_result" => {
                    if let Some((t0, cat)) = pending.remove(st(c, "tool_use_id")) {
                        match tools.iter_mut().find(|(k, _)| *k == cat) {
                            Some((_, total)) => *total += ts - t0,
                            None => tools.push((cat, ts - t0)),
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    if let Some(first) = first {
        tools.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.push(("modelo".to_string(), (last - first - tools.iter().map(|t| t.1).sum::<f64>()).round() as i64));
        out.extend(tools.into_iter().map(|(k, v)| (k, v.round() as i64)));
    }
    cache.insert(path.to_path_buf(), (modified, out.clone()));
    out
}

fn step(label: String, kind: &str, cycle: Option<i64>, start: f64, dur: f64, call: &str) -> Step {
    Step { label, kind: kind.into(), cycle, start, dur: Some(dur), ok: None, call: call.into(), waited: 0.0, open: false }
}

/// Run sem evento step: uma etapa por calls/<nome>.json (fim = mtime, duração = duration_ms); votos e desempate
/// do mesmo qid viram um conselho.
fn steps_from_calls(calls: &Path) -> Vec<Step> {
    let mut out = Vec::new();
    let mut councils: Vec<(String, f64, f64)> = Vec::new();
    for entry in std::fs::read_dir(calls).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".json") else { continue };
        let ms = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| num(g(&v, "duration_ms")));
        let Some(ms) = ms.filter(|ms| *ms > 0.0) else { continue };
        let Some(end) = entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|m| m.duration_since(SystemTime::UNIX_EPOCH).ok()) else { continue };
        let (end, start) = (end.as_secs_f64(), end.as_secs_f64() - ms / 1000.0);
        let (kind, cycle) = call_kind(stem);
        if kind == "council" {
            let qid = COUNCIL_RE.replace_all(stem, "").into_owned();
            match councils.iter_mut().find(|c| c.0 == qid) {
                Some(c) => (c.1, c.2) = (c.1.min(start), c.2.max(end)),
                None => councils.push((qid, start, end)),
            }
            continue;
        }
        out.push(step(step_label(&kind, cycle), &kind, cycle, start, ms / 1000.0, stem));
    }
    out.extend(councils.into_iter().map(|(_, start, end)| step("conselho".into(), "council", None, start, end - start, "")));
    out
}

pub struct StepRow {
    pub step: Step,
    pub tools: Vec<(String, i64)>,
    pub running: bool,
}

/// Etapas da tarefa: os eventos (ou, em run antiga, os calls/), a divisão por ferramenta de cada chamada e a
/// etapa em curso, com o relógio correndo.
pub fn task_steps(run_dir: &Path, state: &Value, events: &[Value], tid: &str, at: f64, cache: &mut SplitCache) -> Vec<StepRow> {
    let calls = run_dir.join(tid).join("calls");
    let mut list = steps(events, tid);
    if !list.iter().any(|s| !s.call.is_empty()) {
        let mut legacy = steps_from_calls(&calls);
        legacy.extend(list.into_iter().filter(|s| s.kind == "verify" || s.kind == "wait"));
        legacy.sort_by(|a, b| a.start.total_cmp(&b.start));
        list = legacy;
    }
    let mut rows: Vec<StepRow> = list
        .into_iter()
        .map(|mut s| {
            if s.kind == "review"
                && let Some(review) = events.iter().rfind(|e| st(e, "type") == "review" && st(e, "task") == tid && g(e, "cycle").as_i64() == s.cycle)
            {
                s.ok = Some(st(review, "verdict") == "approved");
            }
            if s.open {
                s.dur = Some(at - s.start);
            }
            let tools = if s.call.is_empty() { Vec::new() } else { tool_split(&calls.join(format!("{}.stream.jsonl", s.call)), cache) };
            StepRow { step: s, tools, running: false }
        })
        .collect();
    let t = g(g(state, "tasks"), tid);
    let phase = st(t, "phase");
    if let Some(since) = num(g(t, "active_since")).filter(|_| !phase.is_empty() && phase != "done") {
        let cycle = g(t, "cycle").as_i64().unwrap_or(1);
        let label = format!("{}{}", phase_label(phase), if matches!(phase, "exec" | "verify" | "review") { format!(" c{cycle}") } else { String::new() });
        rows.push(StepRow { step: step(label, "running", None, since, at - since, ""), tools: Vec::new(), running: true });
    }
    rows
}

fn bar(frac: f64, width: usize) -> String {
    let eighths = (frac.clamp(0.0, 1.0) * width as f64 * 8.0).round() as usize;
    let (full, rest) = (eighths / 8, eighths % 8);
    let mut out = "█".repeat(full);
    if rest > 0 {
        out.push(['▏', '▎', '▍', '▌', '▋', '▊', '▉'][rest - 1]);
    }
    if out.is_empty() { "▏".into() } else { out }
}

fn pad(text: &str, width: usize) -> String {
    let cut: String = text.chars().take(width).collect();
    format!("{cut}{}", " ".repeat(width.saturating_sub(cut.chars().count())))
}

/// Fluxo e uma linha por etapa: duração, barra proporcional ao tempo ativo e a divisão por ferramenta. Estado
/// por símbolo e texto (✓ ✗ ▶), nada por cor.
pub fn steps_lines(rows: &[StepRow]) -> Vec<(String, Weight)> {
    if rows.is_empty() {
        return vec![("Nenhuma etapa registrada ainda: elas aparecem quando a tarefa começa.".into(), Weight::Faint)];
    }
    let dur = |r: &StepRow| r.step.dur.unwrap_or(0.0);
    let total = rows.iter().filter(|r| r.step.kind != "wait").map(dur).sum::<f64>().max(1.0);
    let wait: f64 = rows.iter().filter(|r| r.step.kind == "wait").map(dur).sum();
    let all: Vec<Step> = rows.iter().map(|r| r.step.clone()).collect();
    let mut out = vec![
        (format!("fluxo: {}", flow(&all)), Weight::Strong),
        (format!("ativo {}{}", fmt_dur(Some(total)), if wait > 0.0 { format!(" · espera {}", fmt_dur(Some(wait))) } else { String::new() }), Weight::Normal),
        (String::new(), Weight::Normal),
    ];
    for r in rows {
        let s = &r.step;
        let label = pad(&format!("{}{}{}", if r.running || s.open { "▶ " } else { "  " }, s.label, mark(s)), 22);
        let when = if r.running { fmt_hms(s.dur) } else { fmt_dur(s.dur) };
        let when = format!("{}{when}", " ".repeat(8usize.saturating_sub(when.chars().count())));
        if s.kind == "wait" {
            out.push((format!("{label} {when}  (fora do ativo)"), Weight::Faint));
            continue;
        }
        let frac = dur(r) / total;
        let tools: Vec<String> = r.tools.iter().filter(|(_, v)| *v >= 1).map(|(k, v)| format!("{k} {}", fmt_dur(Some(*v as f64)))).collect();
        let mut extra = if r.running { "  em curso".to_string() } else if tools.is_empty() { String::new() } else { format!("  {}", tools.join(" · ")) };
        if s.waited > 0.0 {
            extra += &format!(" · limite/erro {}", fmt_dur(Some(s.waited)));
        }
        out.push((format!("{label} {when}  {} {:>3}%{extra}", pad(&bar(frac, 24), 25), (frac * 100.0).round() as i64), if r.running { Weight::Strong } else { Weight::Normal }));
    }
    out
}

/// As etapas na coluna estreita da Visão: nome, tempo, barra e parte do tempo ativo. A divisão por ferramenta fica
/// em Tarefa → Etapas. Sem altura para todas, valem as mais recentes.
pub fn steps_compact(rows: &[StepRow], width: usize, height: usize) -> Vec<(String, Weight)> {
    if rows.is_empty() {
        return vec![("Nenhuma etapa ainda.".into(), Weight::Faint)];
    }
    let dur = |r: &StepRow| r.step.dur.unwrap_or(0.0);
    let sum = |wait: bool| rows.iter().filter(|r| (r.step.kind == "wait") == wait).map(dur).sum::<f64>();
    let (total, wait) = (sum(false).max(1.0), sum(true));
    let mut out = vec![(format!("ativo {}{}", fmt_dur(Some(total)), if wait > 0.0 { format!(" · espera {}", fmt_dur(Some(wait))) } else { String::new() }), Weight::Normal)];
    let room = height.saturating_sub(1).max(1);
    let skip = if rows.len() > room { rows.len() + 1 - room } else { 0 };
    if skip > 0 {
        out.push((format!("  +{skip} anteriores"), Weight::Faint));
    }
    let name = 20.min(width.saturating_sub(16));
    for r in &rows[skip.min(rows.len() - 1)..] {
        let s = &r.step;
        let label = pad(&format!("{}{}{}", if r.running || s.open { "▶ " } else { "  " }, s.label, mark(s)), name);
        let when = if r.running { fmt_hms(s.dur) } else { fmt_dur(s.dur) };
        let head = format!("{label} {when:>8}");
        if s.kind == "wait" {
            out.push((format!("{head}  fora do ativo"), Weight::Faint));
            continue;
        }
        let frac = dur(r) / total;
        let cells = width.saturating_sub(name + 9 + 7);
        let graph = if cells >= 4 { format!("  {}", pad(&bar(frac, cells), cells)) } else { String::new() };
        out.push((format!("{head}{graph} {:>3}%", (frac * 100.0).round() as i64), if r.running { Weight::Strong } else { Weight::Normal }));
    }
    out
}
