//! Uma sessão nova por tarefa, mas sabendo onde está na fila: o bloco PROGRESS do prompt (o que já foi feito, a
//! tarefa atual, o que falta) e as mensagens do usuário que ainda não chegaram a uma sessão retomada.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::config::stem;
use crate::journal::{current_events, from_user, result_text};
use crate::val::{arr, clip, g, head, py, slice, st, truthy};

/// A primeira linha com texto do arquivo da tarefa, sem a marcação.
pub fn title(file: &Path) -> String {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    for line in text.lines() {
        let s = line.trim_start_matches(|c: char| "#>-*".contains(c) || c.is_whitespace()).trim();
        if !s.is_empty() {
            return if s.chars().count() <= 110 { s.to_string() } else { format!("{}…", head(s, 109)) };
        }
    }
    "(vazia)".into()
}

fn applies(ev: &Value, task: &str) -> bool {
    !truthy(g(ev, "for_task")) || st(ev, "for_task") == task
}

/// Notas e decisões do usuário que valem para a tarefa.
pub fn user_messages<'a>(events: impl IntoIterator<Item = &'a Value>, task: &str) -> Vec<String> {
    let mut out = Vec::new();
    for e in events {
        let hour = slice(st(e, "ts"), 11, 16);
        if st(e, "type") == "note" && applies(e, task) {
            out.push(format!("- ({hour}) {}", py(g(e, "text"))));
        } else if st(e, "type") == "decision" && from_user(e) && st(e, "task") == task {
            let line = format!(
                "- ({hour}) Decisão trocada pelo usuário: **{}** → `{}` — {}. {}",
                py(g(e, "question")), py(g(e, "choice")), py(g(e, "label")), st(e, "why")
            );
            out.push(line.trim_end().to_string());
        }
    }
    out
}

pub fn progress(events: &[Value], task_files: &[PathBuf], current: &str) -> String {
    let events = current_events(events);
    let mut ends: HashMap<&str, &Value> = HashMap::new();
    let mut execs: HashMap<&str, &Value> = HashMap::new();
    for e in &events {
        match st(e, "type") {
            "task_end" => ends.insert(st(e, "task"), e),
            "exec" => execs.insert(st(e, "task"), e),
            _ => None,
        };
    }
    let ids: Vec<String> = task_files.iter().map(|f| stem(f)).collect();
    let pos = ids.iter().position(|i| i == current).map_or("?".to_string(), |p| (p + 1).to_string());
    let mut lines = vec![format!(
        "Fila com {} tarefa(s); esta é a `{current}` ({pos} de {}). As outras rodam em sessões próprias: faça só esta, \
         sem adiantar nem refazer as outras.",
        ids.len(), ids.len()
    )];
    let done: Vec<&String> = ids.iter().filter(|i| ends.contains_key(i.as_str()) && i.as_str() != current).collect();
    if !done.is_empty() {
        lines.extend([String::new(), "Já feito (confira no `git log` se precisar do detalhe):".into()]);
        let null = Value::Null;
        for i in done {
            let (e, x) = (ends[i.as_str()], execs.get(i.as_str()).copied().unwrap_or(&null));
            let res = result_text(st(e, "result")).map_or_else(|| py(g(e, "result")), |r| r.replace("**", ""));
            let source = if truthy(g(x, "summary")) { st(x, "summary") } else { st(e, "reason") };
            let summary = source.split_whitespace().collect::<Vec<_>>().join(" ");
            let commits: Vec<String> =
                arr(x, "commits").iter().map(|c| format!("`{}` {}", head(st(c, "hash"), 9), py(g(c, "message")))).collect();
            let commits = if commits.is_empty() { String::new() } else { format!(" Commits: {}", commits.join(" · ")) };
            lines.push(format!("- `{i}` — {res}. {summary}{commits}"));
            // problema de ambiente ou dado que ela esbarrou: a sessão seguinte não precisa redescobrir
            let pend: Vec<String> = arr(x, "pending").iter().take(3).map(|p| clip(&py(p), 200)).collect();
            if !pend.is_empty() {
                lines.push(format!("  Pendências que ela deixou: {}", pend.join(" · ")));
            }
        }
    }
    let rest: Vec<&PathBuf> =
        task_files.iter().filter(|f| !ends.contains_key(stem(f).as_str()) && stem(f) != current).collect();
    if !rest.is_empty() {
        lines.extend([String::new(), "Falta depois desta (não adiante):".into()]);
        lines.extend(rest.iter().map(|f| format!("- `{}` — {}", stem(f), title(f))));
    }
    let msgs = user_messages(events.iter().copied(), current);
    if !msgs.is_empty() {
        lines.extend([
            String::new(),
            "Mensagens do usuário durante a execução (valem como instrução do dono do projeto):".into(),
        ]);
        lines.extend(msgs);
    }
    lines.join("\n")
}

pub fn inbox_block(msgs: &[String]) -> String {
    format!(
        "\n\n## Mensagem nova do usuário (enviada durante a execução)\n\n{}\n\nIsto vale como instrução do dono do \
         projeto e tem prioridade sobre o plano onde houver conflito.\n",
        msgs.join("\n")
    )
}
