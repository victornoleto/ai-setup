//! O que o painel mostra, lido do run dir (sem terminal: testável). Nada depende de cor: estado por glifo e texto.
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use chrono::{Local, TimeZone};
use regex::Regex;
use serde_json::Value;

use crate::config::{stem, task_files};
use crate::context::title;
use crate::journal::{cost_parts, current_events, epoch, event_line};
use crate::store::{RunStore, active_seconds, now};
use crate::val::{g, head, num, py, slice, st, truthy};

pub fn phase_label(phase: &str) -> &str {
    match phase {
        "start" => "começando",
        "plan" => "planejando",
        "plan_questions" => "conselho do plano",
        "exec" | "exec_answers" => "executando",
        "exec_questions" => "conselho da execução",
        "review_questions" => "conselho da revisão",
        "takeover_questions" => "conselho do takeover",
        "final_review_questions" => "conselho da revisão final",
        "clean" | "final_clean" => "arrumando a árvore",
        "verify" => "verificando",
        "review" => "revisando",
        "takeover" | "takeover_answers" => "planejador assumiu",
        "final_verify" => "verificação final",
        "final_review" => "revisão final",
        other => other,
    }
}

/// A fase como título, para quem não conhece os nomes internos: "Execução · ciclo 1".
pub fn phase_title(phase: &str, cycle: i64) -> String {
    let name = match phase {
        "plan" => "Planejamento",
        "exec" | "exec_answers" => "Execução",
        "verify" => "Verificação",
        "review" => "Revisão",
        "takeover" | "takeover_answers" => "Planejador assumiu",
        "final_verify" => "Verificação final",
        "final_review" => "Revisão final",
        other => phase_label(other),
    };
    if matches!(phase, "exec" | "exec_answers" | "verify" | "review") { format!("{name} · ciclo {cycle}") } else { name.into() }
}

fn result_row(result: &str) -> Option<(&'static str, &'static str)> {
    Some(match result {
        "ok" => ("✓", "ok"),
        "ok_takeover" => ("✓", "ok, assumida"),
        "ok_usuario" => ("✓", "ok, aceita pelo usuário"),
        "failed" => ("✗", "FALHOU"),
        "blocked" => ("✗", "BLOQUEADA"),
        "skipped" => ("⊘", "pulada"),
        _ => return None,
    })
}

pub fn fmt_dur(secs: Option<f64>) -> String {
    let Some(s) = secs.map(|s| s as i64) else { return String::new() };
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else {
        format!("{} h {:02}", s / 3600, s % 3600 / 60)
    }
}

pub fn fmt_hms(secs: Option<f64>) -> String {
    let Some(s) = secs.map(|s| (s as i64).max(0)) else { return String::new() };
    format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskRow {
    pub id: String,
    /// ✓ ok · ✗ falhou · ⊘ pulada · ▶ em curso · ⏸ pausada ou esperando · `·` pendente
    pub glyph: String,
    pub status: String,
    pub extra: String,
    pub title: String,
}

impl TaskRow {
    pub fn head(&self) -> String {
        let extra = if self.extra.is_empty() { String::new() } else { format!(" · {}", self.extra) };
        format!("{} {}  {}{extra}", self.glyph, self.id, self.status)
    }
}

pub fn paused(events: &[&Value]) -> bool {
    let mut state = false;
    for e in events.iter().filter(|e| st(e, "type") == "notice") {
        match st(e, "kind") {
            "paused" => state = true,
            "resumed" | "stopped" | "interrupted" => state = false,
            _ => {}
        }
    }
    state
}

pub fn task_rows(state: &Value, events: &[Value], at: Option<f64>) -> Vec<TaskRow> {
    let events = current_events(events);
    let ends: HashMap<&str, &Value> = events.iter().filter(|e| st(e, "type") == "task_end").map(|e| (st(e, "task"), *e)).collect();
    let is_paused = paused(&events);
    let at = at.unwrap_or_else(now);
    let waiting = st(g(state, "open_ask"), "task");
    let null = Value::Null;
    let mut rows = Vec::new();
    for f in task_files(Path::new(st(state, "queue"))) {
        let id = stem(&f);
        let t = g(g(state, "tasks"), &id);
        let (result, phase) = (st(t, "result"), st(t, "phase"));
        let (mut glyph, mut status, mut extra);
        if let Some((gl, label)) = result_row(result) {
            (glyph, status) = (gl, label.to_string());
            extra = ends.get(id.as_str()).map_or(String::new(), |e| fmt_hms(num(g(e, "active_s")).or_else(|| num(g(e, "duration_s")))));
        } else if !phase.is_empty() && phase != "done" {
            glyph = if is_paused { "⏸" } else { "▶" };
            status = phase_label(phase).to_string();
            let cycle = t.get("cycle").unwrap_or(&null).as_i64().unwrap_or(1);
            if matches!(phase, "exec" | "exec_answers" | "exec_questions" | "verify" | "review" | "review_questions") && cycle != 0 {
                status += &format!(" c{cycle}");
            }
            // ativo: a espera não corre
            extra = if truthy(g(t, "started")) { fmt_hms(Some(active_seconds(t, Some(at)))) } else { String::new() };
        } else {
            (glyph, status, extra) = ("·", "pendente".to_string(), String::new());
        }
        if !waiting.is_empty() && id == waiting {
            (glyph, status) = ("⏸", "esperando você".to_string());
        }
        let cost: f64 = g(g(state, "cost_by"), &id).as_object().map_or(0.0, |o| o.values().filter_map(num).sum());
        if cost != 0.0 {
            extra += &format!("{}US$ {cost:.2}", if extra.is_empty() { "" } else { " · " });
        }
        rows.push(TaskRow { id, glyph: glyph.into(), status, extra, title: title(&f) });
    }
    rows
}

pub fn timeline_line(e: &Value) -> Option<String> {
    event_line(e).map(|line| format!("{} {line}", slice(st(e, "ts"), 11, 16)))
}

/// Horário previsto de término: média do tempo ativo das tarefas terminadas × o que falta (a em curso conta o
/// que sobra). Tempo ativo, não de parede: a espera pelo usuário não entra na média nem no que já correu.
pub fn eta(events: &[&Value], rows: &[TaskRow], at: f64, tasks: &Value) -> Option<f64> {
    let durs: Vec<f64> = events
        .iter()
        .filter(|e| st(e, "type") == "task_end" && st(e, "result") != "skipped")
        .filter_map(|e| num(g(e, "active_s")).or_else(|| num(g(e, "duration_s"))))
        .collect();
    let pending = rows.iter().filter(|r| r.glyph == "·").count() as f64;
    let running: Vec<&str> = rows.iter().filter(|r| r.glyph == "▶" || r.glyph == "⏸").map(|r| r.id.as_str()).collect();
    if durs.is_empty() || (pending == 0.0 && running.is_empty()) {
        return None;
    }
    let avg = durs.iter().sum::<f64>() / durs.len() as f64;
    let current = running.last().map_or(0.0, |t| (avg - active_seconds(g(tasks, t), Some(at))).max(0.0));
    Some(at + avg * pending + current)
}

pub fn clock(epoch_secs: f64) -> String {
    Local.timestamp_opt(epoch_secs as i64, 0).single().map_or(String::new(), |d| d.format("%H:%M").to_string())
}

/// "motor rodando", "⏸ esperando você · 00:03:10"…
pub fn engine_status(state: &Value, events: &[&Value], alive: bool, at: f64) -> String {
    let ended = events.iter().any(|e| st(e, "type") == "run_end");
    let ask = g(state, "open_ask");
    if truthy(ask) && !ended {
        return format!("⏸ esperando você · {}", fmt_hms(Some(at - num(g(ask, "opened")).unwrap_or(at))));
    }
    if ended {
        "terminou".into()
    } else if paused(events) && alive {
        "⏸ pausado".into()
    } else if alive {
        "rodando".into()
    } else {
        "parado".into()
    }
}

pub fn header(state: &Value, events: &[Value], rows: &[TaskRow], alive: bool, at: Option<f64>) -> String {
    let events = current_events(events);
    let at = at.unwrap_or_else(now);
    let run_start = events.iter().find(|e| st(e, "type") == "run_start");
    let run_end = events.iter().find(|e| st(e, "type") == "run_end");
    let done = rows.iter().filter(|r| r.glyph == "✓" || r.glyph == "⊘").count();
    let elapsed = run_start.map_or(String::new(), |rs| {
        fmt_hms(Some(run_end.map_or(at, |e| epoch(st(e, "ts"))) - epoch(st(rs, "ts"))))
    });
    let end = if run_end.is_none() { eta(&events, rows, at, g(state, "tasks")) } else { None };
    let queue = run_start.and_then(|rs| rs.get("queue")).map(py).unwrap_or_else(|| "?".into());
    format!(
        "orq · {queue} · {done}/{} tarefas · motor {} · {elapsed}{} · US$ {:.2} estimado{}",
        rows.len(),
        engine_status(state, &events, alive, at),
        end.map_or(String::new(), |e| format!(" · termina ~{}", clock(e))),
        num(g(state, "cost")).unwrap_or(0.0),
        if truthy(g(state, "cost_unknown")) { " (parcial)" } else { "" }
    )
}

/// Linhas do custo: total por papel e cada tarefa (ou só as que começam com `prefix`).
pub fn cost_lines(store: &RunStore, prefix: &str) -> Vec<String> {
    let by = store.cost_by();
    let sum = |roles: &Value| roles.as_object().map_or(0.0, |o| o.values().filter_map(num).sum::<f64>());
    let mut lines = Vec::new();
    if prefix.is_empty() {
        let mut total = serde_json::Map::new();
        for roles in by.values().filter_map(Value::as_object) {
            for (role, v) in roles {
                let old = total.get(role).and_then(num).unwrap_or(0.0);
                total.insert(role.clone(), serde_json::json!(old + num(v).unwrap_or(0.0)));
            }
        }
        let parts = Some(cost_parts(&Value::Object(total))).filter(|p| !p.is_empty()).unwrap_or_else(|| "—".into());
        lines.push(format!("custo estimado · total US$ {:.2}: {parts}", store.cost()));
        if let Some(outside) = by.get("").filter(|v| truthy(v)) {
            lines.push(format!("  fora de tarefa: {}", cost_parts(outside)));
        }
    }
    let mut tasks: Vec<&String> = by.keys().filter(|k| !k.is_empty() && k.starts_with(prefix)).collect();
    tasks.sort();
    lines.extend(tasks.iter().map(|k| format!("  {k}: US$ {:.2} · {}", sum(&by[k.as_str()]), cost_parts(&by[k.as_str()]))));
    let missing: i64 = store
        .top_map("cost_unknown")
        .iter()
        .filter(|(k, _)| prefix.is_empty() || k.starts_with(prefix))
        .flat_map(|(_, roles)| roles.as_object().into_iter().flat_map(|o| o.values()))
        .filter_map(Value::as_i64)
        .sum();
    if missing != 0 {
        lines.push(format!("total parcial: custo não informado em {missing} tentativa(s)"));
    }
    if lines.is_empty() {
        lines.push(format!("✗ nenhuma tarefa '{prefix}' com custo"));
    }
    lines
}

/// +/- de código de uma tarefa. `files` vazio: run antiga, só o total (do `git diff --stat`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Diff {
    pub add: u64,
    pub rem: u64,
    pub nfiles: usize,
    pub files: Vec<(u64, u64, String)>,
}

static STAT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d+) files? changed(?:, (\d+) insertions?\(\+\))?(?:, (\d+) deletions?\(-\))?").unwrap()
});

impl Diff {
    pub fn from_numstat(text: &str) -> Diff {
        let files: Vec<(u64, u64, String)> = text
            .lines()
            .filter_map(|line| {
                let mut parts = line.splitn(3, '\t');
                let (a, r, path) = (parts.next()?, parts.next()?, parts.next()?);
                Some((a.parse().unwrap_or(0), r.parse().unwrap_or(0), path.to_string())) // binário vem como "-\t-"
            })
            .collect();
        Diff { add: files.iter().map(|f| f.0).sum(), rem: files.iter().map(|f| f.1).sum(), nfiles: files.len(), files }
    }

    pub fn from_stat(text: &str) -> Option<Diff> {
        let m = STAT_RE.captures(text)?;
        let n = |i: usize| m.get(i).and_then(|x| x.as_str().parse().ok()).unwrap_or(0);
        Some(Diff { add: n(2), rem: n(3), nfiles: n(1) as usize, files: Vec::new() })
    }

    pub fn summary(&self) -> String {
        format!("+{} −{} · {} arq", self.add, self.rem, self.nfiles)
    }
}

/// Terminada: a entrega gravada no task_end. Em curso: `git diff --numstat <base>` ao vivo (inclui o não
/// commitado; arquivo novo não rastreado só entra depois do commit).
pub fn task_diff(state: &Value, events: &[Value], tid: &str) -> Option<Diff> {
    let events = current_events(events);
    let of = |kind: &str| events.iter().rev().copied().find(|e| st(e, "type") == kind && st(e, "task") == tid);
    if let Some(end) = of("task_end") {
        let d = g(end, "delivery");
        return match d.get("numstat") {
            Some(numstat) => Some(Diff::from_numstat(numstat.as_str().unwrap_or(""))),
            None => Diff::from_stat(st(d, "stat")),
        };
    }
    let start = of("task_start")?;
    // multi-repo: o da tarefa
    let repo = Some(st(start, "repo")).filter(|r| !r.is_empty()).or_else(|| state.pointer("/config/run/repo")?.as_str())?;
    let base = Some(st(start, "base")).filter(|b| !b.is_empty() && *b != "none")?;
    // o diff não pode pegar o index.lock e derrubar um commit do executor; ele ignora o GIT_OPTIONAL_LOCKS (git 2.43)
    let out = Command::new("git").args(["-C", repo, "-c", "diff.autoRefreshIndex=false", "diff", "--numstat", base]).env("GIT_OPTIONAL_LOCKS", "0").output().ok()?;
    out.status.success().then(|| Diff::from_numstat(&String::from_utf8_lossy(&out.stdout)))
}

/// Lê só o que foi acrescentado a um arquivo desde a última leitura.
pub struct Tail {
    pub path: PathBuf,
    pos: u64,
}

impl Tail {
    pub fn new(path: PathBuf) -> Tail {
        Tail { path, pos: 0 }
    }

    pub fn read(&mut self) -> Vec<String> {
        let mut data = Vec::new();
        let ok = std::fs::File::open(&self.path).and_then(|mut fh| {
            fh.seek(SeekFrom::Start(self.pos))?;
            fh.read_to_end(&mut data)
        });
        if ok.is_err() {
            return Vec::new();
        }
        let cut = data.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1); // só linhas completas
        self.pos += cut as u64;
        String::from_utf8_lossy(&data[..cut]).lines().map(str::to_string).collect()
    }
}

/// O texto de uma linha de tarefa para o operador: `- ▶ \`01-a\` executando c1 — título`.
pub fn row_for_operator(row: &TaskRow, repo: &Path) -> String {
    let extra = if row.extra.is_empty() { String::new() } else { format!(" · {}", row.extra) };
    format!("- {} `{}` {}{extra} — {} · repo {}", row.glyph, row.id, row.status, head(&row.title, 110), repo.display())
}
