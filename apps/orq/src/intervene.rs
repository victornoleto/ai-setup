//! Intervenção do usuário: a fila pausa, avisa (painel e ntfy) e espera a resposta a uma pergunta com opções. A
//! pergunta aberta mora em state.json (open_ask): sobrevive a um `orq resume`.
use std::time::Duration;

use serde_json::{Value, json};

use crate::council::{self, points_label};
use crate::engine::{CallOpts, Engine, Flow, Problem, R, Task, hms, prompt};
use crate::journal::USER;
use crate::notify;
use crate::store::now;
use crate::val::{arr, g, num, st, truthy};

const POLL_S: f64 = 15.0;
/// Rodadas de texto livre antes de pedir o número de uma opção.
const MAX_ROUNDS: i64 = 3;
const ACTIONS: [&str; 5] = ["retry", "replan", "accept", "skip", "stop"];

fn new_id() -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let hex = format!("{nanos:x}");
    hex[hex.len().saturating_sub(8)..].to_string()
}

#[allow(clippy::too_many_arguments)]
pub fn new_ask(task: &str, kind: &str, phase: &str, question: &str, diagnosis: &str, options: Vec<Value>, recommended: &str, deadline: Option<f64>) -> Value {
    json!({"id": new_id(), "task": task, "kind": kind, "phase": phase, "question": question, "diagnosis": diagnosis,
           "options": options, "recommended": recommended, "deadline": deadline, "rounds": 0, "opened": now(), "reply": ""})
}

pub fn match_option(ask: &Value, text: &str) -> Option<Value> {
    let text = text.trim();
    let options = arr(ask, "options");
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        if let Some(opt) = text.parse::<usize>().ok().filter(|n| (1..=options.len()).contains(n)) {
            return Some(options[opt - 1].clone());
        }
    }
    options.iter().find(|o| st(o, "id") == text).cloned()
}

/// Grava a pergunta, registra o evento e avisa. Reabrir a mesma (resume) não repete o aviso.
fn open(eng: &Engine, ask: &Value) {
    if eng.s.top("open_ask").is_some_and(|open| st(&open, "id") == st(ask, "id")) {
        return;
    }
    eng.s.set_top("open_ask", ask.clone());
    let mut ev = json!({});
    for key in ["id", "task", "kind", "question", "diagnosis", "options", "recommended"] {
        ev[key] = g(ask, key).clone();
    }
    eng.s.event("ask", ev);
    let payload = eng.notifier.borrow().as_ref().map(|cfg| notify::ask_payload(cfg, &eng.queue_name(), ask));
    match payload {
        Some(p) => eng.notify(&p.title, &p.message, p.priority, &p.actions),
        None => notify::desktop(&format!("{} precisa de você: {}", st(ask, "task"), st(ask, "question"))),
    }
    if matches!(st(ask, "kind"), "blocked" | "failed" | "council") {
        eng.narrate_auto(st(ask, "task")); // só agora: o resumo lê a pergunta no report
    }
}

/// Espera a resposta (painel, `orq send` ou ntfy). → o texto, ou None se o prazo venceu.
pub async fn wait(eng: &Engine, ask: &mut Value) -> R<Option<String>> {
    open(eng, ask);
    let (mut next_poll, mut last_remind) = (0.0, now());
    loop {
        eng.drain();
        eng.s.healthy().map_err(Flow::Fatal)?; // pergunta que não foi gravada nunca seria respondida
        if eng.stop.get() {
            return Err(Flow::Stop);
        }
        if let Some(answer) = eng.s.top_map("answers").get(st(ask, "id")).and_then(Value::as_str) {
            return Ok(Some(answer.to_string()));
        }
        let at = now();
        let deadline = num(g(ask, "deadline")).filter(|d| *d != 0.0);
        if deadline.is_some_and(|d| at >= d) {
            return Ok(None);
        }
        let notifier = eng.notifier.borrow().clone();
        if let Some(cfg) = notifier.filter(|_| at >= next_poll) {
            // o ponto de leitura mora na pergunta: continuar a mesma pergunta não reentrega respostas velhas
            let since = Some(st(ask, "since").to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| (num(g(ask, "opened")).unwrap_or(at) as i64).to_string());
            let polled = tokio::task::spawn_blocking(move || notify::poll(&cfg, &since)).await;
            if let Ok((msgs, since)) = polled {
                for m in msgs {
                    let _ = eng.s.send(&format!("/answer {m}"), "ntfy");
                }
                ask["since"] = json!(since);
            }
            eng.s.set_top("open_ask", ask.clone());
            next_poll = at + POLL_S;
            continue; // a resposta do ntfy entra já no próximo drain
        }
        if deadline.is_none() && at - last_remind >= eng.cfg.intervene_seconds("reminder") as f64 {
            eng.notify(&format!("orq {} · lembrete: {} ainda precisa de você", eng.queue_name(), st(ask, "task")), &notify::clip(st(ask, "question"), 200), 4, &[]);
            last_remind = at;
        }
        let _ = tokio::time::timeout(Duration::from_secs_f64(eng.poll_interval.get()), eng.resumed.notified()).await;
    }
}

pub fn close(eng: &Engine, ask: &Value, answer: Value) {
    eng.forget_answer(st(ask, "id"));
    eng.s.set_top("open_ask", Value::Null);
    answered(eng, ask, answer);
}

/// Resposta "parar": registra e deixa a pergunta aberta; o `orq resume` volta a ela.
pub fn keep_open(eng: &Engine, ask: &Value, answer: Value) {
    eng.forget_answer(st(ask, "id"));
    answered(eng, ask, answer);
}

fn answered(eng: &Engine, ask: &Value, answer: Value) {
    let mut ev = json!({"id": g(ask, "id"), "task": g(ask, "task"), "kind": g(ask, "kind"), "question": g(ask, "question")});
    for (k, v) in answer.as_object().into_iter().flatten() {
        ev[k] = v.clone();
    }
    eng.s.event("ask_answer", ev);
}

/// Decisão com 2 ou 2,5 pts: pergunta ao usuário; sem resposta no prazo, fica a do conselho. → linha do prompt.
pub async fn council(eng: &Engine, t: &Task, dec: &Value, ask: Option<Value>) -> R<String> {
    let points = points_label(num(g(dec, "points")).unwrap_or(0.0));
    let (question, choice, label) = (st(dec, "question"), st(dec, "choice"), st(dec, "label"));
    let mut ask = ask.unwrap_or_else(|| {
        let votes: Vec<&str> = arr(dec, "votes").iter().map(|v| st(v, "option_id")).collect();
        let options = arr(dec, "options")
            .iter()
            .map(|o| {
                let mut o = o.clone();
                o["action"] = json!("");
                o["note"] = json!("");
                o
            })
            .collect();
        let diagnosis = format!("Conselho sem unanimidade ({points} pts; votos {}). Escolheu `{choice}` — {label}: {}", votes.join(", "), st(dec, "why"));
        let deadline = now() + eng.cfg.intervene_seconds("decision_timeout") as f64;
        new_ask(&t.id, "council", &eng.s.get_str(&t.id, "phase").unwrap_or_default(), question, &diagnosis, options, choice, Some(deadline))
    });
    ask["qid"] = g(dec, "qid").clone();
    loop {
        let Some(text) = wait(eng, &mut ask).await? else {
            close(eng, &ask, json!({"timeout": true, "choice": choice}));
            eng.s.notice("decision_no_user", &format!("Sem resposta: segue com `{choice}` — {label}."), &t.id);
            eng.notify(&format!("orq {} · {}: a decisão seguiu sem você", eng.queue_name(), t.id), &notify::clip(question, 200), 3, &[]);
            return Ok(format!("- **{question}** → `{choice}` — {label} (conselho, {points} pontos; o usuário não respondeu no prazo)."));
        };
        let (picked, picked_label) = match match_option(&ask, &text) {
            Some(opt) => (st(&opt, "id").to_string(), st(&opt, "label").to_string()),
            None => match interpret(eng, t, &ask, &text).await? {
                Interpreted::Open(updated) => {
                    ask = updated; // a pergunta continua aberta (com a resposta do operador)
                    continue;
                }
                Interpreted::Done(out) => match arr(&ask, "options").iter().find(|o| st(o, "id") == st(&out, "option_id")) {
                    Some(opt) => (st(opt, "id").to_string(), st(opt, "label").to_string()),
                    None => (USER.to_string(), Some(st(&out, "note")).filter(|n| !n.is_empty()).unwrap_or(&text).to_string()),
                },
            },
        };
        close(eng, &ask, json!({"choice": picked, "answer": text}));
        return Ok(council::record_user(&eng.s, &t.id, dec, &picked, &picked_label, "Escolhida pelo usuário.", "")?);
    }
}

pub fn fallback_ask(task: &str, p: &Problem) -> Value {
    let what = if p.result == "blocked" { "bloqueada" } else { "falhou" };
    let phase = p.phase.as_str();
    new_ask(
        task, &p.result, phase, &format!("{task} {what}: {} O que fazer?", notify::clip(&p.reason, 150)),
        "O operador não montou a pergunta; estas são as opções padrão.",
        vec![
            json!({"id": "1", "label": format!("Tentar de novo (fase {phase})"), "detail": "", "action": "retry", "note": ""}),
            json!({"id": "2", "label": "Pular a tarefa", "detail": "", "action": "skip", "note": ""}),
            json!({"id": "3", "label": "Parar a fila", "detail": "", "action": "stop", "note": ""}),
        ],
        "1", None,
    )
}

fn usable_options(out: &Value) -> Vec<Value> {
    arr(out, "options").iter().filter(|o| ACTIONS.contains(&st(o, "action"))).take(4).cloned().collect()
}

fn recommended<'a>(out: &'a Value, opts: &'a [Value]) -> &'a str {
    let rec = st(out, "recommended");
    if opts.iter().any(|o| st(o, "id") == rec) { rec } else { st(&opts[0], "id") }
}

/// O operador (só leitura) lê o report e o log e monta a pergunta; sem resposta útil, as opções padrão.
async fn build_failure_ask(eng: &Engine, t: &Task, p: &Problem) -> R<Value> {
    let text = prompt("intervene", &[
        ("REPO", t.cfg.repo().display().to_string()),
        ("RUN_DIR", eng.s.dir.display().to_string()),
        ("TASK_ID", t.id.clone()),
        ("KIND", p.result.clone()),
        ("PHASE", p.phase.as_str().to_string()),
        ("REASON", p.reason.clone()),
    ])?;
    let (out, _) = eng.call(Some(t), "operator", &format!("intervene-{}", hms()), "ask", &text, CallOpts::background()).await?;
    let out = out.unwrap_or(Value::Null);
    let opts = usable_options(&out);
    let mut ask = if opts.len() < 2 {
        fallback_ask(&t.id, p)
    } else {
        let rec = recommended(&out, &opts).to_string();
        new_ask(&t.id, &p.result, p.phase.as_str(), st(&out, "question"), st(&out, "diagnosis"), opts, &rec, None)
    };
    ask["reason"] = json!(p.reason);
    Ok(ask)
}

/// Bloqueio ou falha: pergunta ao usuário e espera o tempo que for. → (ação, nota)
pub async fn failure(eng: &Engine, t: &Task, p: &Problem, ask: Option<Value>) -> R<(String, String)> {
    let mut ask = match ask {
        Some(ask) => ask,
        None => build_failure_ask(eng, t, p).await?,
    };
    loop {
        let text = wait(eng, &mut ask).await?.unwrap_or_default();
        let (action, note) = match match_option(&ask, &text) {
            Some(opt) => (st(&opt, "action").to_string(), st(&opt, "note").to_string()),
            None => match interpret(eng, t, &ask, &text).await? {
                Interpreted::Open(updated) => {
                    ask = updated;
                    continue;
                }
                Interpreted::Done(out) => (
                    Some(st(&out, "action")).filter(|a| !a.is_empty()).unwrap_or("retry").to_string(),
                    Some(st(&out, "note")).filter(|n| !n.is_empty()).unwrap_or(&text).to_string(),
                ),
            },
        };
        if action == "stop" {
            keep_open(eng, &ask, json!({"action": action, "answer": text}));
            return Err(Flow::Stop);
        }
        close(eng, &ask, json!({"action": action, "note": note, "answer": text}));
        return Ok((action, note));
    }
}

/// O operador lê a resposta em texto livre e diz se basta (e o que fazer) ou o que falta.
async fn resolve(eng: &Engine, t: &Task, ask: &Value, text: &str) -> R<Option<Value>> {
    let options: Vec<String> = arr(ask, "options")
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let action = Some(st(o, "action")).filter(|a| !a.is_empty()).map_or(String::new(), |a| format!(" — ação {a}"));
            format!("{}) `{}` {}{action}", i + 1, st(o, "id"), st(o, "label"))
        })
        .collect();
    let body = prompt("resolve", &[
        ("REPO", t.cfg.repo().display().to_string()),
        ("RUN_DIR", eng.s.dir.display().to_string()),
        ("TASK_ID", t.id.clone()),
        ("KIND", st(ask, "kind").to_string()),
        ("QUESTION", st(ask, "question").to_string()),
        ("DIAGNOSIS", st(ask, "diagnosis").to_string()),
        ("OPTIONS", options.join("\n")),
        ("ANSWER", text.to_string()),
    ])?;
    Ok(eng.call(Some(t), "operator", &format!("resolve-{}", hms()), "resolve", &body, CallOpts::background()).await?.0)
}

/// A pergunta continua aberta com a resposta do operador; com `follow`, a pergunta nova entra no lugar.
fn reask(eng: &Engine, ask: &Value, reply: &str, follow: Option<&Value>) -> Value {
    eng.forget_answer(st(ask, "id"));
    let rounds = g(ask, "rounds").as_i64().unwrap_or(0) + 1;
    let mut new = ask.clone();
    new["rounds"] = json!(rounds);
    new["reply"] = json!(reply);
    if let Some(follow) = follow.filter(|_| rounds < MAX_ROUNDS) {
        let opts = usable_options(follow);
        if opts.len() >= 2 {
            new["recommended"] = json!(recommended(follow, &opts));
            new["question"] = g(follow, "question").clone();
            new["diagnosis"] = g(follow, "diagnosis").clone();
            new["options"] = json!(opts);
            new["id"] = json!(new_id());
            new["opened"] = json!(now());
        }
    }
    if rounds >= MAX_ROUNDS {
        new["reply"] = json!(format!("{}Responda com o número de uma opção.", if reply.is_empty() { String::new() } else { format!("{reply} ") }));
    }
    eng.s.event("ask_reply", json!({"id": g(ask, "id"), "task": g(ask, "task"), "text": g(&new, "reply")}));
    if g(&new, "id") != g(ask, "id") {
        eng.s.set_top("open_ask", Value::Null);
        open(eng, &new); // pergunta nova: evento e aviso de novo
    } else {
        eng.s.set_top("open_ask", new.clone());
    }
    new
}

enum Interpreted {
    /// A resposta bastou: a saída do operador.
    Done(Value),
    /// A pergunta (atualizada) continua aberta.
    Open(Value),
}

/// Texto livre → a saída do operador quando basta; senão, a pergunta que continua aberta.
async fn interpret(eng: &Engine, t: &Task, ask: &Value, text: &str) -> R<Interpreted> {
    if g(ask, "rounds").as_i64().unwrap_or(0) >= MAX_ROUNDS {
        return Ok(Interpreted::Open(reask(eng, ask, "", None)));
    }
    let Some(out) = resolve(eng, t, ask, text).await? else {
        return Ok(Interpreted::Open(reask(eng, ask, "Não entendi — responda com o número de uma opção.", None)));
    };
    if !truthy(g(&out, "sufficient")) {
        let follow = Some(g(&out, "follow_up")).filter(|f| f.is_object() && st(ask, "kind") != "council");
        return Ok(Interpreted::Open(reask(eng, ask, st(&out, "reply"), follow)));
    }
    Ok(Interpreted::Done(out))
}
