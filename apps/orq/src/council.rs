//! Conselho: N votantes independentes em paralelo, contagem e desempate.
//! Pontos: unânime = 3 · maioria = 2 · sem maioria, decidida pelo desempatador = 2,5.
use std::io::Write;
use std::sync::LazyLock;

use futures_util::future::join_all;
use regex::Regex;
use serde_json::{Value, json};

use crate::engine::{CallOpts, Engine, R, Task, hms, prompt};
use crate::journal::{USER, from_user};
use crate::store::{RunStore, now, now_iso};
use crate::val::{arr, g, num, st};

static UNSAFE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^A-Za-z0-9_-]").unwrap());

/// → (opção, pontos) ou None (empate: vai ao desempatador).
pub fn tally(votes: &[Value], n: usize) -> Option<(String, f64)> {
    let mut counts: Vec<(&str, usize)> = Vec::new(); // ordem de chegada desempata, como o Counter
    for v in votes {
        let id = st(v, "option_id");
        match counts.iter_mut().find(|(k, _)| *k == id) {
            Some(entry) => entry.1 += 1,
            None => counts.push((id, 1)),
        }
    }
    let (top_id, top) = counts.iter().copied().reduce(|best, c| if c.1 > best.1 { c } else { best })?;
    if top == n {
        Some((top_id.to_string(), 3.0))
    } else if top * 2 > n {
        Some((top_id.to_string(), 2.0))
    } else {
        None
    }
}

pub fn points_label(p: f64) -> String {
    if p == 2.5 { "2,5".into() } else { (p as i64).to_string() }
}

fn valid(vote: &Option<Value>, ids: &[&str]) -> bool {
    vote.as_ref().is_some_and(|v| ids.contains(&st(v, "option_id")))
}

fn append(path: &std::path::Path, text: &str) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(text.as_bytes())?;
    Ok(())
}

/// Decide uma dúvida; grava o evento e o decisions.md. → a linha de resposta, ou None em falha.
pub async fn decide(eng: &Engine, t: &Task, source: &str, q: &Value) -> R<Option<String>> {
    let qid = UNSAFE_RE.replace_all(st(q, "id"), "-").into_owned(); // vem do modelo e entra em nome de arquivo
    let options = arr(q, "options");
    let ids: Vec<&str> = options.iter().map(|o| st(o, "id")).collect();
    let options_md: Vec<String> = options.iter().map(|o| format!("- `{}` — {}: {}", st(o, "id"), st(o, "label"), st(o, "detail"))).collect();
    let dir = t.dir.join("council").join(format!("{}-{qid}", hms()));
    std::fs::create_dir_all(&dir)?;
    let n = eng.cfg.voters();
    let mut common: Vec<(&str, String)> = vec![
        ("VOTERS", n.to_string()),
        ("REPO", t.cfg.repo().display().to_string()),
        ("TASK_ID", t.id.clone()),
        ("PLAN_FILE", t.plan_file.display().to_string()),
        ("SOURCE", source.to_string()),
        ("TASK", t.text.trim_end_matches('\n').to_string()),
        ("RULES", t.cfg.rules_text()?.trim_end_matches('\n').to_string()),
        ("QUESTION", st(q, "question").to_string()),
        ("QCONTEXT", st(q, "context").to_string()),
        ("OPTIONS", options_md.join("\n")),
        ("PROGRESS", eng.progress(t)),
    ];
    let vote_prompt = prompt("vote", &common)?;
    std::fs::write(dir.join("vote.md"), &vote_prompt)?;
    eng.s.log(&format!("conselho: {qid} ({n} votantes)"), "");
    let (t0, started_iso) = (now(), now_iso());

    let one = async |i: usize, suffix: &str| -> R<Option<Value>> {
        Ok(eng.call(Some(t), "voter", &format!("vote-{qid}-{i}{suffix}"), "vote", &vote_prompt, CallOpts::default()).await?.0)
    };
    let mut results: Vec<Option<Value>> = Vec::new();
    for res in join_all((1..=n).map(|i| one(i, ""))).await {
        results.push(res?);
    }
    // voto inválido: nova chamada, as de todos os votantes ao mesmo tempo
    let again: Vec<usize> = (1..=n).filter(|i| !valid(&results[i - 1], &ids)).collect();
    for i in &again {
        eng.s.log(&format!("conselho: voto {i} inválido, nova chamada"), "");
    }
    for (i, res) in again.iter().zip(join_all(again.iter().map(|i| one(*i, "-b"))).await) {
        results[i - 1] = res?;
    }
    let mut votes: Vec<Value> = Vec::new();
    for (i, vote) in results.iter().enumerate().filter(|(_, v)| valid(v, &ids)) {
        let vote = vote.as_ref().unwrap_or(&Value::Null);
        std::fs::write(dir.join(format!("vote-{}.json", i + 1)), vote.to_string())?;
        votes.push(json!({"voter": i + 1, "option_id": g(vote, "option_id"), "rationale": g(vote, "rationale")}));
    }
    if votes.is_empty() {
        eng.s.notice("error", &format!("Conselho sem nenhum voto válido para '{qid}'."), &t.id);
        return Ok(None);
    }

    let (choice, points, tb_rationale) = match tally(&votes, n) {
        Some((choice, points)) => (choice, points, String::new()),
        None => {
            eng.s.log(&format!("conselho: sem maioria em {qid}, desempate"), "");
            let lines: Vec<String> = votes.iter().map(|v| format!("- Conselheiro {}: `{}` — {}", g(v, "voter"), st(v, "option_id"), st(v, "rationale"))).collect();
            common.push(("VOTES", lines.join("\n")));
            let tb_prompt = prompt("tiebreak", &common)?;
            std::fs::write(dir.join("tiebreak.md"), &tb_prompt)?;
            let mut tb = None;
            for suffix in ["", "-b"] {
                tb = eng.call(Some(t), "tiebreak", &format!("tiebreak-{qid}{suffix}"), "vote", &tb_prompt, CallOpts::default()).await?.0;
                if valid(&tb, &ids) {
                    break;
                }
            }
            let Some(tb) = tb.filter(|v| ids.contains(&st(v, "option_id"))) else {
                eng.s.notice("error", &format!("Desempate sem resposta válida para '{qid}'."), &t.id);
                return Ok(None);
            };
            std::fs::write(dir.join("tiebreak.json"), tb.to_string())?;
            (st(&tb, "option_id").to_string(), 2.5, st(&tb, "rationale").to_string())
        }
    };
    eng.s.event("step", json!({
        "task": t.id, "role": "council", "call": format!("council-{qid}"), "qid": g(q, "id"), "voters": n,
        "started": started_iso, "duration_s": ((now() - t0) * 10.0).round() / 10.0}));

    let label = options.iter().find(|o| st(o, "id") == choice).map_or("", |o| st(o, "label"));
    let why = if tb_rationale.is_empty() {
        votes.iter().find(|v| st(v, "option_id") == choice).map_or("", |v| st(v, "rationale")).to_string()
    } else {
        tb_rationale.clone()
    };
    let points_json = if points == 2.5 { json!(2.5) } else { json!(points as i64) };
    let decision = eng.s.event("decision", json!({
        "task": t.id, "source": source, "qid": g(q, "id"), "question": g(q, "question"), "context": g(q, "context"),
        "options": g(q, "options"), "votes": votes, "choice": choice, "label": label, "points": points_json,
        "tiebreak": tb_rationale, "why": why}));
    Ok(Some(answer(t, &decision)?))
}

/// A linha de resposta de uma decisão gravada nos eventos; a do conselho entra no decisions.md, se ainda não estiver.
pub fn answer(t: &Task, dec: &Value) -> anyhow::Result<String> {
    let (question, choice, label, why) = (st(dec, "question"), st(dec, "choice"), st(dec, "label"), st(dec, "why"));
    if from_user(dec) {
        return Ok(user_line(question, choice, label, why));
    }
    let pts = points_label(num(g(dec, "points")).unwrap_or(0.0));
    let entry = format!("## {question} ({pts} pontos)\n\nPerguntado por: {}. Escolha: `{choice}` — {label}.\n\nPor quê: {why}\n\n", st(dec, "source"));
    if !std::fs::read_to_string(&t.decisions_file).is_ok_and(|text| text.contains(&entry)) {
        append(&t.decisions_file, &entry)?;
    }
    Ok(format!("- **{question}** → `{choice}` — {label} (conselho, {pts} pontos). Por quê: {why}"))
}

fn user_line(question: &str, choice: &str, label: &str, why: &str) -> String {
    format!("- **{question}** → `{choice}` — {label} (decisão do usuário). {why}")
}

/// Decisão do usuário sobre uma pergunta do conselho: evento + decisions.md. → a linha para o prompt.
pub fn record_user(store: &RunStore, task: &str, orig: &Value, choice: &str, label: &str, why: &str, command_id: &str) -> anyhow::Result<String> {
    let question = st(orig, "question");
    // reentrega do mesmo comando: o evento e a linha do decisions.md já existem
    let repeated = !command_id.is_empty() && store.events().iter().any(|e| st(e, "type") == "decision" && st(e, "command_id") == command_id);
    if !repeated {
        store.event("decision", json!({
            "task": task, "source": USER, "qid": g(orig, "qid"), "question": question,
            "context": st(orig, "context"), "options": g(orig, "options"), "votes": [], "choice": choice,
            "label": label, "points": null, "tiebreak": "", "why": why, "override": choice != st(orig, "choice"),
            "command_id": command_id}));
        append(&store.dir.join(task).join("decisions.md"), &format!("## {question} (decisão do usuário)\n\nEscolha: `{choice}` — {label}. {why}\n\n"))?;
    }
    Ok(user_line(question, choice, label, why))
}
