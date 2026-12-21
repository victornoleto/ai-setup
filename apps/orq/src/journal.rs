//! events.jsonl → journal.md (o jsonl é a fonte; o .md nunca é editado à mão) e a linha curta de cada evento,
//! usada no orq.log e na linha do tempo do painel. Etiquetas em texto e negrito: nada depende de cor.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use serde_json::Value;

use crate::val::{arr, clip, g, head, num, py, s, slice, st, truthy};

/// Quem dirige a fila: decisões e aceites dele levam estes valores no journal.
pub const USER: &str = "usuario";
pub const OK_USER: &str = "ok_usuario";
pub const OK_RESULTS: [&str; 4] = ["ok", "ok_takeover", OK_USER, "skipped"];

pub fn from_user(e: &Value) -> bool {
    st(e, "source") == USER
}

pub fn result_text(r: &str) -> Option<&'static str> {
    Some(match r {
        "ok" => "ok",
        "ok_takeover" => "**ok (assumida pelo planejador)**",
        "failed" => "**FALHOU**",
        "blocked" => "**BLOQUEADA**",
        "skipped" => "pulada",
        OK_USER => "**ok (aceita pelo usuário)**",
        _ => return None,
    })
}

fn verdict_label(v: &Value) -> String {
    match v.as_str() {
        Some("approved") => "aprovada".into(),
        Some("changes") => "**reprovada**".into(),
        _ => py(v),
    }
}

fn status_label(v: &Value) -> String {
    match v.as_str() {
        Some("done") => "concluída".into(),
        Some("needs_decision") => "parou com dúvida".into(),
        Some("blocked") => "**bloqueada**".into(),
        _ => py(v),
    }
}

pub fn notice_label(kind: &str) -> &'static str {
    match kind {
        "limit_wait" | "limit_giveup" => "LIMITE DE USO",
        "account_switch" => "TROCA DE CONTA",
        "timeout" => "TIMEOUT",
        "error" => "ERRO",
        "interrupted" => "INTERROMPIDO",
        "resumed" => "RETOMADA",
        "retry" => "REFEITA",
        "paused" => "PAUSA",
        "stopped" => "PARADA",
        "control" => "AJUSTE",
        "note" => "NOTA",
        "operator" => "OPERADOR",
        "dirty_tree" => "ÁRVORE SUJA",
        "no_commits" => "SEM COMMIT",
        "decision_no_user" => "DECISÃO SEM USUÁRIO",
        "background_killed" => "BACKGROUND MORTO",
        "readonly_wrote" => "ESCRITA FORA DE HORA",
        "orphans" => "PROCESSO ÓRFÃO",
        _ => "AVISO",
    }
}

/// Texto numa célula de tabela ou numa linha só: `|` escapado, quebras viram espaço.
pub fn esc(v: &Value) -> String {
    let text = s(v).replace('|', "\\|");
    let mut out = String::with_capacity(text.len());
    let mut in_break = false;
    for c in text.chars() {
        if c == '\n' {
            if !in_break {
                out.push(' ');
            }
            in_break = true;
        } else {
            in_break = false;
            out.push(c);
        }
    }
    out
}

/// `esc` de um campo opcional: ausente vira vazio.
fn esc_opt(e: &Value, k: &str) -> String {
    e.get(k).map(esc).unwrap_or_default()
}

pub fn pts(p: &Value) -> String {
    match num(p) {
        Some(x) if x == 2.5 => "2,5".into(),
        Some(x) if x.fract() == 0.0 => format!("{}", x as i64),
        _ => s(p),
    }
}

pub fn link(t: &str) -> String {
    format!("[{t}]({t}/report.md)")
}

const COST_PARTS: [(&str, &[&str]); 6] = [
    ("planejador", &["planner"]),
    ("executor", &["executor"]),
    ("revisor final", &["reviewer"]),
    ("conselho", &["voter", "tiebreak"]),
    ("operador", &["operator"]),
    ("narrador", &["narrator"]),
];

/// {"planner": 0.4, "voter": 0.1, …} → "planejador US$ 0.40 · conselho US$ 0.10" (estimativa).
pub fn cost_parts(by_role: &Value) -> String {
    COST_PARTS
        .iter()
        .map(|(label, roles)| (label, roles.iter().map(|r| num(g(by_role, r)).unwrap_or(0.0)).sum::<f64>()))
        .filter(|(_, v)| *v != 0.0)
        .map(|(label, v)| format!("{label} US$ {v:.2}"))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn sum_values(v: &Value) -> f64 {
    v.as_object().map(|o| o.values().filter_map(num).sum()).unwrap_or(0.0)
}

fn fmt_num(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

pub fn dur(secs: Option<f64>) -> String {
    match secs {
        None => "—".into(),
        Some(x) if x < 60.0 => format!("{} s", fmt_num(x)),
        Some(x) => format!("{} min", (x / 60.0).floor() as i64),
    }
}

/// Duração de parede e, quando difere (espera pelo usuário, motor parado), a ativa entre parênteses.
pub fn dur_both(e: &Value) -> String {
    let (d, a) = (num(g(e, "duration_s")), num(g(e, "active_s")));
    let mut out = dur(d);
    if let (Some(d), Some(a)) = (d, a) {
        if a < d - 60.0 {
            out += &format!(" (ativa {})", dur(Some(a)));
        }
    }
    out
}

pub fn result_label(r: &Value) -> String {
    match r {
        Value::Null => "em andamento".into(),
        other => other.as_str().and_then(result_text).map(str::to_string).unwrap_or_else(|| py(other)),
    }
}

fn verify_label(e: &Value) -> String {
    if truthy(g(e, "ok")) {
        "passou".into()
    } else if truthy(g(e, "timed_out")) {
        "**estourou o timeout**".into()
    } else {
        format!("**falhou** (código {})", py(g(e, "exit")))
    }
}

fn hm(ts: &str) -> String {
    head(ts, 16).replacen('T', " ", 1)
}

fn is(e: &Value, t: &str) -> bool {
    st(e, "type") == t
}

fn task_is(e: &Value, t: &str) -> bool {
    g(e, "task").as_str() == Some(t)
}

/// O último evento de cada tarefa, na ordem da fila (sem tarefa por último).
fn last_per_task<'a>(evs: impl Iterator<Item = &'a Value>) -> Vec<&'a Value> {
    let mut groups: BTreeMap<(bool, String), &Value> = BTreeMap::new();
    for e in evs {
        let key = g(e, "task").as_str();
        groups.insert((key.is_none(), key.unwrap_or("").to_string()), e);
    }
    groups.into_values().collect()
}

fn bullets(items: &[Value]) -> String {
    items.iter().map(|i| format!("- {}", esc(i))).collect::<Vec<_>>().join("\n")
}

pub fn section(e: &Value) -> Option<String> {
    Some(match st(e, "type") {
        "plan" => {
            let kind = if truthy(g(e, "revised")) {
                " (rascunho refeito)"
            } else if truthy(g(e, "draft")) {
                " (rascunho)"
            } else if truthy(g(e, "revalidated")) {
                " (revalidado)"
            } else {
                ""
            };
            let rel = py(g(e, "plan_rel"));
            format!("### Plano{kind}\n\n{}\n\nArquivo: [{rel}]({rel})\n", py(g(e, "summary")))
        }
        "decision" => {
            let who = if from_user(e) { "usuário (pelo painel)".to_string() } else { py(g(e, "source")) };
            let head = if g(e, "points").is_null() {
                "do usuário".to_string()
            } else {
                format!("**{} pontos**", pts(g(e, "points")))
            };
            let mut out = format!(
                "### Decisão — {} ({head})\n\nPerguntado por: {who}. {}\n\n| Opção | Votos |\n|---|---|\n",
                esc(g(e, "question")),
                esc_opt(e, "context")
            );
            let votes = arr(e, "votes");
            let rows: Vec<String> = arr(e, "options")
                .iter()
                .map(|o| {
                    let voters: Vec<String> =
                        votes.iter().filter(|v| g(v, "option_id") == g(o, "id")).map(|v| s(g(v, "voter"))).collect();
                    let voters = if voters.is_empty() { "—".to_string() } else { voters.join(", ") };
                    let chosen = if g(o, "id") == g(e, "choice") { " **← escolhida**" } else { "" };
                    format!("| `{}` — {}{chosen} | {voters} |", py(g(o, "id")), esc(g(o, "label")))
                })
                .collect();
            out += &rows.join("\n");
            out += "\n\n";
            out += &votes
                .iter()
                .map(|v| format!("- Conselheiro {} (`{}`): {}", py(g(v, "voter")), py(g(v, "option_id")), esc(g(v, "rationale"))))
                .collect::<Vec<_>>()
                .join("\n");
            if truthy(g(e, "tiebreak")) {
                out += &format!("\n- **Desempate** (`{}`): {}", py(g(e, "choice")), esc(g(e, "tiebreak")));
            }
            if truthy(g(e, "override")) {
                out += &format!("\n- **Trocada pelo usuário** para `{}`: {}", py(g(e, "choice")), esc_opt(e, "why"));
            }
            out + "\n"
        }
        "exec" => {
            let mut out = format!(
                "### Ciclo {} — execução ({}): {}\n\n{}\n",
                py(g(e, "cycle")),
                py(g(e, "actor")),
                status_label(g(e, "status")),
                py(g(e, "summary"))
            );
            if truthy(g(e, "commits")) {
                let commits: Vec<String> = arr(e, "commits")
                    .iter()
                    .map(|c| format!("`{}` {}", head(st(c, "hash"), 9), esc(g(c, "message"))))
                    .collect();
                out += &format!("\nCommits: {}\n", commits.join(" · "));
            }
            if truthy(g(e, "checks")) {
                let checks: Vec<String> = arr(e, "checks")
                    .iter()
                    .map(|c| format!("- `{}` → {}", esc(g(c, "command")), esc(g(c, "result"))))
                    .collect();
                out += &format!("\nVerificações:\n{}\n", checks.join("\n"));
            }
            if truthy(g(e, "pending")) {
                out += &format!("\n**Pendente:**\n{}\n", bullets(arr(e, "pending")));
            }
            out
        }
        "review" => {
            let mut out = format!(
                "### Ciclo {} — revisão ({}): {}\n\n{}\n",
                py(g(e, "cycle")),
                py(g(e, "reviewer")),
                verdict_label(g(e, "verdict")),
                py(g(e, "summary"))
            );
            if truthy(g(e, "issues")) {
                let rows: Vec<String> = arr(e, "issues")
                    .iter()
                    .map(|i| {
                        format!("| {} | {} | {} | {} |", py(g(i, "severity")), esc(g(i, "where")), esc(g(i, "what")), esc(g(i, "fix")))
                    })
                    .collect();
                out += &format!("\n| Sev. | Onde | O quê | Correção |\n|---|---|---|---|\n{}\n", rows.join("\n"));
            }
            if truthy(g(e, "highlights")) {
                out += &format!("\n**Destaques:**\n{}\n", bullets(arr(e, "highlights")));
            }
            out
        }
        "ask" => {
            let opts: Vec<String> = arr(e, "options")
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    let rec = if g(o, "id") == g(e, "recommended") { " **← recomendada**" } else { "" };
                    format!("{}. `{}` {}{rec}", i + 1, py(g(o, "id")), esc(g(o, "label")))
                })
                .collect();
            format!(
                "### Pergunta ao usuário ({})\n\n{}\n\n{}\n\n{}\n",
                py(g(e, "kind")),
                esc(g(e, "question")),
                esc_opt(e, "diagnosis"),
                opts.join("\n")
            )
        }
        "ask_reply" => format!("*Operador:* {}\n", esc_opt(e, "text")),
        "ask_answer" if st(e, "kind") != "council" => {
            let note = if truthy(g(e, "note")) { format!(": {}", esc(g(e, "note"))) } else { String::new() };
            format!("**Resposta do usuário:** {} → `{}`{note}\n", esc_opt(e, "answer"), py(g(e, "action")))
        }
        "verify" => {
            let log = py(g(e, "log_rel"));
            format!(
                "### Ciclo {} — verificação automática: {}\n\n`{}` em {}. Saída: [{log}]({log})\n",
                py(g(e, "cycle")),
                verify_label(e),
                esc(g(e, "command")),
                dur(num(g(e, "duration_s")))
            )
        }
        "notice" => format!("> **[{}]** {}\n", notice_label(st(e, "kind")), esc(g(e, "text"))),
        "task_end" => {
            let mut cost = String::new();
            if truthy(g(e, "cost")) {
                cost = format!("\n\nCusto estimado: US$ {:.2} ({})", sum_values(g(e, "cost")), cost_parts(g(e, "cost")));
            }
            if truthy(g(e, "cost_unknown")) {
                cost += &format!("\n\nTotal parcial: custo não informado em {} tentativa(s).", py(g(e, "cost_unknown")));
            }
            let reason = if truthy(g(e, "reason")) { py(g(e, "reason")) } else { String::new() };
            format!("### Resultado: {}\n\n{reason}{cost}\n", result_label(g(e, "result")))
        }
        _ => return None,
    })
}

// Aviso que pede conferência do dono, sempre; e aviso que só pede se a tarefa não terminou bem (erro já superado,
// árvore já arrumada). O resto (pausa, retomada, espera de limite, troca de conta) é operação: fim do journal.
const ATTENTION: [&str; 5] = ["no_commits", "decision_no_user", "limit_giveup", "readonly_wrote", "orphans"];
const ATTENTION_IF_NOT_OK: [&str; 4] = ["error", "timeout", "dirty_tree", "background_killed"];

pub fn needs_attention(e: &Value, ends: &HashMap<&str, &Value>) -> bool {
    let kind = st(e, "kind");
    if ATTENTION.contains(&kind) {
        return true;
    }
    let result = ends.get(st(e, "task")).map(|end| st(end, "result")).unwrap_or("");
    ATTENTION_IF_NOT_OK.contains(&kind) && !OK_RESULTS.contains(&result)
}

fn notice_line(e: &Value) -> String {
    let task = if truthy(g(e, "task")) { format!("{} — ", link(st(e, "task"))) } else { String::new() };
    format!("- **[{}]** {task}{}", notice_label(st(e, "kind")), esc(g(e, "text")))
}

fn opt_note(e: &Value) -> String {
    if truthy(g(e, "note")) { format!(": {}", esc(g(e, "note"))) } else { String::new() }
}

pub fn render(history: &[Value]) -> String {
    let ev = current_events(history);
    let null = Value::Null;
    let rs = ev.iter().copied().find(|e| is(e, "run_start")).unwrap_or(&null);
    let run_end = ev.iter().copied().find(|e| is(e, "run_end"));
    let te: Vec<&Value> = ev.iter().copied().filter(|e| is(e, "task_end")).collect();
    let order: BTreeSet<&str> =
        ev.iter().filter(|e| is(e, "task_start") || is(e, "task_end")).map(|e| st(e, "task")).collect();
    let started: BTreeSet<&str> = ev.iter().filter(|e| is(e, "task_start")).map(|e| st(e, "task")).collect();
    // o último vale: pulada e devolvida (/unskip) depois roda de verdade
    let ends: HashMap<&str, &Value> = te.iter().map(|e| (st(e, "task"), *e)).collect();
    let name = |t: &str| if started.contains(t) { link(t) } else { format!("`{t}`") }; // pulada não tem report.md
    let last_exec = last_per_task(ev.iter().copied().filter(|e| is(e, "exec")));
    let last_review = last_per_task(ev.iter().copied().filter(|e| is(e, "review")));
    let reason = |e: &Value| if truthy(g(e, "reason")) { esc(g(e, "reason")) } else { String::new() };
    let tlink = |e: &Value| link(st(e, "task"));

    let mut attn: Vec<String> = Vec::new();
    attn.extend(te.iter().filter(|e| st(e, "result") == "failed").map(|e| format!("- **[FALHOU]** {} — {}", tlink(e), reason(e))));
    attn.extend(te.iter().filter(|e| st(e, "result") == "blocked").map(|e| format!("- **[BLOQUEIO]** {} — {}", tlink(e), reason(e))));
    attn.extend(te.iter().filter(|e| st(e, "result") == "ok_takeover").map(|e| {
        format!("- **[ASSUMIDA PELO PLANEJADOR]** {} — o executor não passou na revisão em {} ciclos", tlink(e), py(g(rs, "max_cycles")))
    }));
    attn.extend(ev.iter().filter(|e| is(e, "decision") && num(g(e, "points")).is_some_and(|p| p < 3.0)).map(|e| {
        format!("- **[DECISÃO {} pts]** {} — {} → `{}` {}", pts(g(e, "points")), tlink(e), esc(g(e, "question")), py(g(e, "choice")), esc(g(e, "label")))
    }));
    attn.extend(ev.iter().filter(|e| is(e, "decision") && from_user(e)).map(|e| {
        format!("- **[DECISÃO DO USUÁRIO]** {} — {} → `{}` {}", tlink(e), esc(g(e, "question")), py(g(e, "choice")), esc(g(e, "label")))
    }));
    attn.extend(ev.iter().filter(|e| is(e, "ask_answer") && st(e, "kind") != "council").map(|e| {
        format!("- **[INTERVENÇÃO]** {} — {} → {}{}", tlink(e), esc(g(e, "question")), py(g(e, "action")), opt_note(e))
    }));
    attn.extend(ev.iter().filter(|e| is(e, "notice") && needs_attention(e, &ends)).map(|e| notice_line(e)));
    let operation: Vec<String> =
        ev.iter().filter(|e| is(e, "notice") && !needs_attention(e, &ends)).map(|e| notice_line(e)).collect();
    // pendências e destaques são leitura por tarefa (nas seções abaixo), não ação: aqui só a contagem
    let n_pend: usize = last_exec.iter().map(|e| arr(e, "pending").len()).sum();
    let n_high: usize = last_review.iter().map(|e| arr(e, "highlights").len()).sum();
    if n_pend > 0 || n_high > 0 {
        attn.push(format!(
            "- **[PENDÊNCIAS]** {n_pend} pendência(s) e {n_high} destaque(s) da revisão: na seção de cada tarefa, abaixo."
        ));
    }
    if attn.is_empty() {
        attn.push("Nada exige atenção.".into());
    }

    let status = match run_end {
        Some(end) => {
            let cost: f64 = match g(end, "cost") {
                Value::String(text) => text.parse().unwrap_or(0.0),
                other => num(other).unwrap_or(0.0),
            };
            let by = if truthy(g(end, "cost_by_role")) { format!(" ({}).", cost_parts(g(end, "cost_by_role"))) } else { ".".into() };
            format!("**Fim:** {} — {}. Custo estimado: US$ {cost:.2}{by}", hm(st(end, "ts")), esc(g(end, "result")))
        }
        None => format!("**Em andamento.** Última atualização: {}.", hm(ev.last().map(|e| st(e, "ts")).unwrap_or(""))),
    };
    let mut lines: Vec<String> = vec![
        format!("# orq — {} — {}", py(g(rs, "queue")), hm(st(rs, "ts"))),
        String::new(),
        format!(
            "Repositório `{}` · conta {} · planejador/revisor {} · executor {} · conselho {}× {}, desempate {} · até {} ciclos",
            py(g(rs, "repo")), py(g(rs, "account")), py(g(rs, "planner")), py(g(rs, "executor")), py(g(rs, "voters")),
            py(g(rs, "voter")), py(g(rs, "tiebreak")), py(g(rs, "max_cycles"))
        ),
        String::new(),
        status,
        String::new(),
        "## Leia primeiro".into(),
        String::new(),
    ];
    lines.extend(attn);
    lines.push(String::new());
    if let Some(summary) = ev.iter().find(|e| is(e, "run_summary")) {
        lines.push(format!("## O que foi entregue\n\n{}\n", st(summary, "text").trim()));
    }
    lines.extend([
        "## Resumo".to_string(),
        String::new(),
        "| # | Tarefa | Resultado | Ciclos | Decisões (3 / 2,5 / 2 pts) | Commits | Duração | Custo |".into(),
        "|---|---|---|---|---|---|---|---|".into(),
    ]);
    let execs_of = |t: &str| -> Vec<&Value> { ev.iter().copied().filter(|e| is(e, "exec") && task_is(e, t)).collect() };
    for (i, t) in order.iter().enumerate() {
        let end = ends.get(t).copied().unwrap_or(&null);
        let cycles = execs_of(t).iter().filter_map(|e| g(e, "cycle").as_i64()).max().unwrap_or(0);
        let points: Vec<Option<f64>> =
            ev.iter().filter(|e| is(e, "decision") && task_is(e, t)).map(|e| num(g(e, "points"))).collect();
        let count = |x: f64| points.iter().filter(|p| **p == Some(x)).count();
        let commits: BTreeSet<&str> = execs_of(t).into_iter().flat_map(|e| arr(e, "commits").iter().map(|c| st(c, "hash"))).collect();
        let cost = if truthy(g(end, "cost")) { format!("US$ {:.2} |", sum_values(g(end, "cost"))) } else { "— |".into() };
        lines.push(format!(
            "| {} | {} | {} | {cycles} | {} / {} / {} | {} | {} | {cost}",
            i + 1, name(t), result_label(g(end, "result")), count(3.0), count(2.5), count(2.0), commits.len(), dur_both(end)
        ));
    }
    lines.push(String::new());
    let all_steps: Vec<Step> = order.iter().flat_map(|t| steps(history, t)).collect();
    if !all_steps.is_empty() {
        lines.push(format!("Tempo por tipo de etapa, somando as tarefas: {}.", steps_summary(&all_steps)));
        lines.push(String::new());
    }
    if let Some(end) = run_end.filter(|e| truthy(g(e, "cost_unknown"))) {
        lines.push(format!("Total parcial: custo não informado em {} tentativa(s).", py(g(end, "cost_unknown"))));
        lines.push(String::new());
    }
    let archives: Vec<String> = history
        .iter()
        .filter(|e| truthy(g(e, "archive")))
        .map(|e| format!("[{}]({}/report.md)", py(g(e, "task")), py(g(e, "archive"))))
        .collect();
    if !archives.is_empty() {
        lines.push(format!("Tentativas anteriores: {}", archives.join(" · ")));
        lines.push(String::new());
    }
    for t in &order {
        let end = ends.get(t).copied();
        let end_v = end.unwrap_or(&null);
        let last = last_exec.iter().rev().copied().find(|e| task_is(e, t)).unwrap_or(&null);
        let review = last_review.iter().rev().copied().find(|e| task_is(e, t)).unwrap_or(&null);
        let delivery = g(end_v, "delivery");
        let stat: Vec<&str> = st(delivery, "stat").lines().collect();
        let mut facts = vec![if end.is_some() { dur_both(end_v) } else { "em andamento".into() }];
        if truthy(g(end_v, "cost")) {
            facts.push(format!("US$ {:.2}", sum_values(g(end_v, "cost"))));
        }
        if truthy(delivery) {
            let tail = stat.last().map(|l| format!(", {}", l.trim())).unwrap_or_default();
            facts.push(format!("{} commit(s){tail}", arr(delivery, "commits").len()));
        }
        let label = if end.is_some() { result_label(g(end_v, "result")) } else { "em andamento".into() };
        lines.extend([format!("### {} — {label}", name(t)), String::new(), facts.join(" · "), String::new()]);
        let st_ = steps(history, t);
        if !st_.is_empty() {
            lines.extend([format!("Tempo: {}", steps_summary(&st_)), String::new()]);
        }
        if truthy(g(last, "summary")) {
            lines.extend([esc(&Value::String(clip(st(last, "summary"), 400))), String::new()]);
        }
        for (title, items) in [
            ("Pendente:", arr(last, "pending")),
            ("Como validar:", arr(review, "validation")),
            ("Destaques da revisão:", arr(review, "highlights")),
        ] {
            if !items.is_empty() {
                lines.push(title.into());
                lines.extend(items.iter().map(|i| format!("- {}", esc(i))));
                lines.push(String::new());
            }
        }
    }
    if !operation.is_empty() {
        lines.extend([
            "## Operação".to_string(),
            String::new(),
            "Pausas, retomadas, esperas e erros já superados. Nada aqui pede ação.".into(),
            String::new(),
        ]);
        lines.extend(operation);
        lines.push(String::new());
    }
    lines.join("\n") + "\n"
}

/// O report.md de uma tarefa, na ordem de quem valida: entrega (commits e arquivos), como validar, pendências e
/// destaques; depois o histórico, cada evento dela em ordem.
pub fn render_task(history: &[Value], t: &str) -> String {
    let ev = current_events(history);
    let null = Value::Null;
    let start = ev.iter().copied().find(|e| is(e, "task_start") && task_is(e, t));
    let end = ev.iter().rev().copied().find(|e| is(e, "task_end") && task_is(e, t));
    let label = end.map(|e| result_label(g(e, "result"))).unwrap_or_else(|| "em andamento".into());
    let mut lines = vec![format!("# {t} — {label}"), String::new(), "[← resumo da execução](../journal.md)".into(), String::new()];
    if let Some(start) = start {
        let d = end.map(|e| format!(" · duração {}", dur_both(e))).unwrap_or_default();
        lines.push(format!(
            "Início {} · base `{}` · tarefa: `{}`{d}",
            slice(st(start, "ts"), 11, 16), head(st(start, "base"), 9), py(g(start, "task_file"))
        ));
        lines.push(String::new());
        // as seções usam caminhos relativos ao run dir; o report mora dentro da pasta da tarefa
        if truthy(g(start, "repo")) {
            lines.extend([format!("Repositório: `{}`", py(g(start, "repo"))), String::new()]);
        }
    }
    let delivery = g(end.unwrap_or(&null), "delivery");
    if truthy(delivery) {
        lines.extend(["## Entrega".to_string(), String::new()]);
        let commits = arr(delivery, "commits");
        if commits.is_empty() {
            lines.push("Nenhum commit.".into());
        }
        lines.extend(commits.iter().map(|c| format!("- `{}`", py(c))));
        lines.push(String::new());
        if truthy(g(delivery, "stat")) {
            lines.extend(["```".to_string(), py(g(delivery, "stat")), "```".into(), String::new()]);
        }
    }
    let review = ev.iter().rev().copied().find(|e| is(e, "review") && task_is(e, t)).unwrap_or(&null);
    let last = ev.iter().rev().copied().find(|e| is(e, "exec") && task_is(e, t)).unwrap_or(&null);
    for (title, items) in [
        ("Como validar", arr(review, "validation")),
        ("Pendente", arr(last, "pending")),
        ("Destaques da revisão", arr(review, "highlights")),
    ] {
        if !items.is_empty() {
            lines.extend([format!("## {title}"), String::new()]);
            lines.extend(items.iter().map(|i| format!("- {}", esc(i))));
            lines.push(String::new());
        }
    }
    lines.extend(["## Histórico".to_string(), String::new()]);
    let inner_link = format!("]({t}/");
    lines.extend(
        ev.iter()
            .filter(|e| task_is(e, t) && !is(e, "task_start"))
            .filter_map(|e| section(e))
            .map(|sec| sec.replace(&inner_link, "](")),
    );
    lines.extend(steps_md(&steps(history, t)));
    lines.join("\n") + "\n"
}

/// `orq review`: por tarefa, o que conferir e o comando que mostra o diff. Texto puro, sem cor.
pub fn render_review(history: &[Value]) -> String {
    let ev = current_events(history);
    let null = Value::Null;
    let mut out: Vec<String> = Vec::new();
    for start in ev.iter().copied().filter(|e| is(e, "task_start")) {
        let t = st(start, "task");
        let end = ev.iter().rev().copied().find(|e| is(e, "task_end") && task_is(e, t));
        let delivery = g(end.unwrap_or(&null), "delivery");
        let commits = arr(delivery, "commits");
        let stat: Vec<&str> = st(delivery, "stat").lines().collect();
        let label = end.map(|e| result_label(g(e, "result")).replace('*', "")).unwrap_or_else(|| "em andamento".into());
        let mut head_line = format!("{t} — {label}");
        if !commits.is_empty() {
            head_line += &format!(" · {} commit(s)", commits.len());
            if let Some(last) = stat.last() {
                head_line += &format!(" · {}", last.trim());
            }
        }
        out.push(head_line);
        if let Some(end) = end {
            if !OK_RESULTS.contains(&st(end, "result")) && truthy(g(end, "reason")) {
                out.push(format!("  motivo: {}", clip(st(end, "reason"), 200)));
            }
        }
        if let Some(first) = commits.first() {
            let sha = py(first).split_whitespace().next().unwrap_or("").to_string();
            out.push(format!("  ver: git -C {} diff {}..{sha}", py(g(start, "repo")), head(st(start, "base"), 9)));
        }
        let review = ev.iter().rev().copied().find(|e| is(e, "review") && task_is(e, t)).unwrap_or(&null);
        let last = ev.iter().rev().copied().find(|e| is(e, "exec") && task_is(e, t)).unwrap_or(&null);
        let decisions: Vec<Value> = ev
            .iter()
            .filter(|e| is(e, "decision") && task_is(e, t) && num(g(e, "points")).is_some_and(|p| p < 3.0))
            .map(|e| {
                Value::String(format!("{} → {} {} ({} pts)", py(g(e, "question")), py(g(e, "choice")), py(g(e, "label")), pts(g(e, "points"))))
            })
            .collect();
        for (title, items) in [
            ("validar", arr(review, "validation")),
            ("decisão sem unanimidade", decisions.as_slice()),
            ("pendente", arr(last, "pending")),
            ("destaque", arr(review, "highlights")),
        ] {
            out.extend(items.iter().map(|i| format!("  {title}: {}", clip(&py(i), 300))));
        }
        out.extend([format!("  detalhe: {t}/report.md"), String::new()]);
    }
    if out.is_empty() { "nenhuma tarefa começou nesta execução\n".into() } else { out.join("\n") }
}

// --- tempo por etapa -----------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub label: String,
    pub kind: String,
    pub cycle: Option<i64>,
    pub start: f64,
    /// None: etapa em curso (pergunta ainda aberta).
    pub dur: Option<f64>,
    /// None: não se aplica.
    pub ok: Option<bool>,
    pub call: String,
    pub waited: f64,
    pub open: bool,
}

fn kind_label(kind: &str) -> &str {
    match kind {
        "plan" => "plano",
        "plan-update" => "plano (atualização)",
        "plan-draft" => "plano (rascunho)",
        "plan-revalidate" => "plano (revalidação)",
        "plan-redraft" => "plano (rascunho refeito)",
        "clean" => "arrumação",
        "council" => "conselho",
        "intervene" => "diagnóstico",
        "resolve" => "operador",
        "narrate" => "narrador",
        other => other,
    }
}

fn group(kind: &str) -> &str {
    match kind {
        "plan" | "plan-update" | "plan-draft" | "plan-revalidate" | "plan-redraft" => "plano",
        "exec" | "clean" => "exec",
        "verify" => "verif",
        "review" => "revisão",
        "wait" => "espera",
        other => other,
    }
}

/// O nome da chamada sem o carimbo de hora do fim ("-HHMMSS").
pub fn call_base(name: &str) -> &str {
    let b = name.as_bytes();
    if b.len() > 7 && b[b.len() - 7] == b'-' && b[b.len() - 6..].iter().all(u8::is_ascii_digit) {
        &name[..name.len() - 7]
    } else {
        name
    }
}

/// Nome da chamada → (tipo, ciclo): "exec-2-101500" → ("exec", 2), "plan-update-101500" → ("plan-update", None).
pub fn call_kind(name: &str) -> (String, Option<i64>) {
    let base = call_base(name);
    for kind in ["exec", "review"] {
        if let Some(n) = base.strip_prefix(kind).and_then(|r| r.strip_prefix('-')) {
            if !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) {
                return (kind.into(), n.parse().ok());
            }
        }
    }
    if ["vote-", "tiebreak-", "council-"].iter().any(|p| base.starts_with(p)) {
        return ("council".into(), None);
    }
    (base.into(), None)
}

pub fn step_label(kind: &str, cycle: Option<i64>) -> String {
    let short = match kind {
        "exec" => "exec",
        "review" => "revisão",
        "verify" => "verif",
        other => return kind_label(other).to_string(),
    };
    format!("{short} c{}", cycle.map_or("None".to_string(), |c| c.to_string()))
}

pub fn epoch(ts: &str) -> f64 {
    if let Ok(dt) = DateTime::parse_from_rfc3339(ts) {
        return dt.timestamp_millis() as f64 / 1000.0;
    }
    NaiveDateTime::parse_from_str(ts, "%Y-%m-%dT%H:%M:%S")
        .ok()
        .and_then(|n| Local.from_local_datetime(&n).single())
        .map_or(0.0, |dt| dt.timestamp() as f64)
}

/// As etapas de uma tarefa, em ordem: chamadas (evento step), verificações e esperas pelo usuário
/// (ask → ask_answer).
pub fn steps(history: &[Value], t: &str) -> Vec<Step> {
    let ev: Vec<&Value> = current_events(history).into_iter().filter(|e| task_is(e, t)).collect();
    let verdicts: HashMap<i64, bool> = ev
        .iter()
        .filter(|e| is(e, "review"))
        .filter_map(|e| Some((g(e, "cycle").as_i64()?, st(e, "verdict") == "approved")))
        .collect();
    let wait = |start: f64, dur: Option<f64>| Step {
        label: "esperando você".into(), kind: "wait".into(), cycle: None, start, dur, ok: None,
        call: String::new(), waited: 0.0, open: dur.is_none(),
    };
    let mut out: Vec<Step> = Vec::new();
    let mut asks: Vec<(&str, &Value)> = Vec::new();
    for e in ev {
        match st(e, "type") {
            "step" => {
                let (kind, cycle) = if st(e, "role") == "council" { ("council".to_string(), None) } else { call_kind(st(e, "call")) };
                let ok = if kind == "review" {
                    cycle.and_then(|c| verdicts.get(&c).copied())
                } else if e.get("ok").is_none_or(truthy) {
                    None
                } else {
                    Some(false)
                };
                out.push(Step {
                    label: step_label(&kind, cycle), kind, cycle, start: epoch(st(e, "started")),
                    dur: Some(num(g(e, "duration_s")).unwrap_or(0.0)), ok, call: st(e, "call").into(),
                    waited: num(g(e, "waited_s")).unwrap_or(0.0), open: false,
                });
            }
            "verify" => {
                let d = num(g(e, "duration_s")).unwrap_or(0.0);
                let start = if truthy(g(e, "started")) { epoch(st(e, "started")) } else { epoch(st(e, "ts")) - d };
                let cycle = g(e, "cycle").as_i64();
                out.push(Step {
                    label: step_label("verify", cycle), kind: "verify".into(), cycle, start, dur: Some(d),
                    ok: Some(truthy(g(e, "ok"))), call: String::new(), waited: 0.0, open: false,
                });
            }
            "ask" => asks.push((st(e, "id"), e)),
            "ask_answer" => {
                if let Some(pos) = asks.iter().position(|(id, _)| *id == st(e, "id")) {
                    let start = epoch(st(asks.remove(pos).1, "ts"));
                    out.push(wait(start, Some(epoch(st(e, "ts")) - start)));
                }
            }
            _ => {}
        }
    }
    out.extend(asks.iter().map(|(_, a)| wait(epoch(st(a, "ts")), None))); // pergunta ainda aberta
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

pub fn mark(step: &Step) -> &'static str {
    match step.ok {
        Some(true) => " ✓",
        Some(false) => " ✗",
        None => "",
    }
}

pub fn flow(st: &[Step]) -> String {
    st.iter().map(|s| format!("{}{}", s.label, mark(s))).collect::<Vec<_>>().join(" → ")
}

/// "plano 6 min · exec 43 min (2×) · verif 34 s (2×) · espera 13 min": soma por tipo de etapa.
pub fn steps_summary(st: &[Step]) -> String {
    let mut tot: Vec<(&str, f64, usize)> = Vec::new();
    for step in st {
        let key = group(&step.kind);
        match tot.iter_mut().find(|(k, _, _)| *k == key) {
            Some(entry) => {
                entry.1 += step.dur.unwrap_or(0.0);
                entry.2 += 1;
            }
            None => tot.push((key, step.dur.unwrap_or(0.0), 1)),
        }
    }
    tot.iter()
        .map(|(k, v, n)| format!("{k} {}{}", dur(Some(v.trunc())), if *n > 1 { format!(" ({n}×)") } else { String::new() }))
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn steps_md(st: &[Step]) -> Vec<String> {
    if st.is_empty() {
        return Vec::new();
    }
    let mut out = vec![
        "## Tempo por etapa".to_string(), String::new(), flow(st), String::new(),
        "| Etapa | Duração | Espera no limite |".into(), "|---|---|---|".into(),
    ];
    out.extend(st.iter().map(|s| {
        let d = s.dur.map_or("em curso".to_string(), |d| dur(Some(d.trunc())));
        let w = if s.waited != 0.0 { dur(Some(s.waited.trunc())) } else { "—".into() };
        format!("| {}{} | {d} | {w} |", s.label, mark(s))
    }));
    out.extend([String::new(), steps_summary(st), String::new()]);
    out
}

/// Uma linha legível por evento (orq.log e linha do tempo). None = evento sem linha.
pub fn event_line(e: &Value) -> Option<String> {
    let task = st(e, "task");
    let plain = |text: String| text.replace("**", "");
    Some(match st(e, "type") {
        "run_resume" => "▶ execução retomada".into(),
        "run_start" => format!("▶ execução começou: fila {}", py(g(e, "queue"))),
        "run_end" => format!("■ execução terminou: {} · US$ {}", py(g(e, "result")), py(g(e, "cost"))),
        "task_start" => format!("▶ {task} começou"),
        "task_end" => {
            let glyph = match st(e, "result") {
                "ok" | "ok_takeover" | OK_USER => "✓",
                "skipped" => "⊘",
                _ => "✗",
            };
            let cycles = e.get("cycles").map(py).unwrap_or_else(|| "1".into());
            format!(
                "{glyph} {task} terminou: {} ({}, {cycles} ciclo(s)) — {}",
                plain(result_label(g(e, "result"))), dur_both(e), clip(st(e, "reason"), 160)
            )
        }
        "plan" => {
            let tag = if truthy(g(e, "draft")) {
                "PLANO · rascunho"
            } else if truthy(g(e, "revalidated")) {
                "PLANO · revalidado"
            } else {
                "PLANO"
            };
            format!("[{tag}] {task}: {}", clip(st(e, "summary"), 300))
        }
        "plan_edit" => {
            let what = if truthy(g(e, "instruction")) { clip(st(e, "instruction"), 200) } else { "editado à mão".into() };
            format!("[PLANO · pedido do dono] {task}: {what}")
        }
        "exec" => {
            let extra = if truthy(g(e, "pending")) { format!(" · {} pendência(s)", arr(e, "pending").len()) } else { String::new() };
            format!(
                "[EXECUÇÃO c{}] {task} ({}): {} · {} commit(s){extra} — {}",
                py(g(e, "cycle")), py(g(e, "actor")), plain(status_label(g(e, "status"))), arr(e, "commits").len(),
                clip(st(e, "summary"), 200)
            )
        }
        "verify" => format!(
            "[VERIFICAÇÃO c{}] {task}: {} · {}",
            py(g(e, "cycle")), plain(verify_label(e)), dur(num(g(e, "duration_s")))
        ),
        "review" => {
            let n = |sev: &str| arr(e, "issues").iter().filter(|i| st(i, "severity") == sev).count();
            format!(
                "[REVISÃO c{}] {task}: {} · problemas alta {} / média {} / baixa {}",
                py(g(e, "cycle")), plain(verdict_label(g(e, "verdict"))), n("alta"), n("media"), n("baixa")
            )
        }
        "decision" => {
            let tag = if from_user(e) { "DECISÃO DO USUÁRIO".to_string() } else { format!("DECISÃO {} pts", pts(g(e, "points"))) };
            let votes: Vec<String> = arr(e, "votes").iter().map(|v| py(g(v, "option_id"))).collect();
            let votes = if votes.is_empty() { String::new() } else { format!(" (votos {})", votes.join(", ")) };
            format!("[{tag}] {task}: {} → `{}` {}{votes}", clip(st(e, "question"), 120), py(g(e, "choice")), py(g(e, "label")))
        }
        "notice" => {
            let who = if task.is_empty() { String::new() } else { format!("{task}: ") };
            format!("[{}] {who}{}", notice_label(st(e, "kind")), clip(st(e, "text"), 300))
        }
        "operator" => {
            let n = arr(e, "commands").len();
            let extra = if n > 0 { format!(" ({n} comando(s) propostos)") } else { String::new() };
            format!("[OPERADOR] {}{extra}", clip(st(e, "reply"), 400))
        }
        "ask" => format!("[PRECISA DE VOCÊ] {task}: {}", clip(st(e, "question"), 200)),
        "ask_reply" => format!("[OPERADOR] {task}: {}", clip(st(e, "text"), 300)),
        "ask_answer" => {
            if st(e, "kind") == "council" {
                return None; // o evento decision já conta
            }
            let note = if truthy(g(e, "note")) { format!(" — {}", clip(st(e, "note"), 200)) } else { String::new() };
            format!("[INTERVENÇÃO] {task}: {}{note}", py(g(e, "action")))
        }
        "run_summary" => format!("[RESUMO] {}", clip(st(e, "text"), 300)),
        "control_ack" => format!("[AJUSTE] {} → {}", py(g(e, "command")), py(g(e, "result"))),
        _ => return None,
    })
}

/// Projeção atual; o JSONL e os reports arquivados preservam todas as tentativas.
pub fn current_events(events: &[Value]) -> Vec<&Value> {
    let is_retry = |e: &Value| is(e, "notice") && st(e, "kind") == "retry";
    let mut retries: HashMap<&str, usize> = HashMap::new();
    let mut resumed: Option<usize> = None;
    for (i, e) in events.iter().enumerate() {
        if is_retry(e) && truthy(g(e, "task")) {
            retries.insert(st(e, "task"), i);
        }
        if is(e, "run_resume") || is_retry(e) || (is(e, "notice") && st(e, "kind") == "resumed") {
            resumed = Some(i);
        }
    }
    events
        .iter()
        .enumerate()
        .filter(|(i, e)| {
            let after_retry = g(e, "task").as_str().and_then(|t| retries.get(t)).is_none_or(|r| i >= r);
            let stale_end = (is(e, "run_end") || is(e, "run_summary")) && resumed.is_some_and(|r| *i < r);
            after_retry && !stale_end
        })
        .map(|(_, e)| e)
        .collect()
}
