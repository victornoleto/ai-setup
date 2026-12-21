mod common;

use std::rc::Rc;
use std::time::Duration;

use common::*;
use orq::engine::{Engine, block_on};
use orq::intervene;
use orq::store::now;
use serde_json::{Value, json};

const ON: &str = "enabled = true";

fn opts() -> Vec<Value> {
    vec![json!({"id": "a", "label": "A", "detail": "", "action": "retry", "note": "n-a"}),
         json!({"id": "b", "label": "B", "detail": "", "action": "skip", "note": ""})]
}

fn script() -> Value {
    json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()]})
}

fn eng(t: &Tmp, script: Value, intervene: &str, extra: &str) -> Rc<Engine> {
    engine(&t.path, &make_queue_with(&t.path, script, Queue { intervene, extra_toml: extra, ..Default::default() }))
}

fn open_ask(e: &Engine) -> Option<Value> {
    e.s.top("open_ask").filter(|a| a.is_object())
}

async fn answer_when_open(e: &Engine, text: &str) {
    wait_for("pergunta aberta", || open_ask(e).is_some()).await;
    e.s.send(&format!("/answer {} {text}", open_ask(e).unwrap()["id"].as_str().unwrap()), "").unwrap();
}

fn execs(e: &Engine) -> Vec<orq::harness::CallRequest> {
    e.fake_calls().into_iter().filter(|c| c.name.starts_with("exec-")).collect()
}

#[test]
fn resposta_pelo_answer() {
    let t = tmp();
    let e = eng(&t, script(), ON, "");
    let mut ask = intervene::new_ask("01-a", "failed", "exec", "E agora?", "d", opts(), "a", None);
    let id = ask["id"].as_str().unwrap().to_string();
    let answer = block_on(async {
        let side = async {
            wait_for("pergunta aberta", || open_ask(&e).is_some_and(|a| a["id"] == id.as_str())).await;
            e.s.send("/answer velho 1", "").unwrap();
            e.s.send(&format!("/answer {id} 2"), "").unwrap();
        };
        tokio::join!(intervene::wait(&e, &mut ask), side).0
    });
    assert_eq!(answer.unwrap().as_deref(), Some("2"));
    assert_eq!(of(&e, "control_ack").iter().map(|a| a["ok"].as_bool().unwrap()).collect::<Vec<_>>(), [false, true]);
    assert_eq!(intervene::match_option(&ask, "2").unwrap()["id"], "b");
    assert_eq!(intervene::match_option(&ask, "a").unwrap()["id"], "a");
    assert!(intervene::match_option(&ask, "talvez").is_none());
    intervene::close(&e, &ask, json!({"action": "skip"}));
    assert!(open_ask(&e).is_none());
    assert_eq!(types(&e).last().unwrap(), "ask_answer");
}

#[test]
fn prazo_vencido() {
    let t = tmp();
    let e = eng(&t, script(), ON, "");
    let mut ask = intervene::new_ask("01-a", "council", "plan_questions", "Q?", "d", opts(), "a", Some(now() + 0.2));
    assert!(block_on(intervene::wait(&e, &mut ask)).unwrap().is_none());
}

// --- conselho sem unanimidade -----------------------------------------------------------------------------------
fn council() -> Value {
    json!({"plan": [{"summary": "s", "questions": [question()]}, plan()], "execute": [exec_ok()], "review": [approved()],
           "voter:vote": [vote("a"), vote("a"), vote("b")]})
}

#[test]
fn conselho_2_pts_pergunta_e_usuario_escolhe() {
    let t = tmp();
    let e = eng(&t, council(), ON, "");
    let ok = run_with(&e, async {
        wait_for("pergunta aberta", || open_ask(&e).is_some()).await;
        let ask = open_ask(&e).unwrap();
        assert!(ask["kind"] == "council" && ask["recommended"] == "a" && ask["options"].as_array().unwrap().len() == 3);
        e.s.send(&format!("/answer {} 2", ask["id"].as_str().unwrap()), "").unwrap();
    });
    assert!(ok);
    let last = of(&e, "decision").pop().unwrap();
    assert_eq!((last["source"].as_str().unwrap(), last["choice"].as_str().unwrap()), ("usuario", "b"));
    assert!(read(find(e.s.dir.join("01-a/calls"), "plan-update-", ".prompt.md")).contains("decisão do usuário"));
}

#[test]
fn conselho_sem_resposta_segue_com_a_escolha() {
    let t = tmp();
    let e = eng(&t, council(), "enabled = true\ndecision_timeout = \"1s\"", "");
    assert!(run(&e));
    assert_eq!(notices(&e, "decision_no_user").len(), 1);
    assert!(read(&e.s.journal_path).contains("[DECISÃO SEM USUÁRIO]"));
    assert!(open_ask(&e).is_none());
    let upd = read(find(e.s.dir.join("01-a/calls"), "plan-update-", ".prompt.md"));
    assert!(upd.contains("`a`") && upd.contains("não respondeu"));
}

#[test]
fn conselho_unanime_nao_pergunta() {
    let t = tmp();
    let e = eng(&t, with(council(), json!({"voter:vote": [vote("a")]})), ON, "");
    assert!(run(&e));
    assert!(of(&e, "ask").is_empty());
}

// --- bloqueio e falha ---------------------------------------------------------------------------------------------
fn ask_out() -> Value {
    json!({"question": "O executor travou. E agora?", "diagnosis": "Faltou a lib X.", "recommended": "1", "options": [
        {"id": "1", "label": "Tentar de novo usando a lib Y", "detail": "", "action": "retry", "note": "use a lib Y"},
        {"id": "2", "label": "Pular", "detail": "", "action": "skip", "note": ""},
        {"id": "3", "label": "Parar a fila", "detail": "", "action": "stop", "note": ""}]})
}

fn blocked() -> Value {
    with(exec_ok(), json!({"_sh": "true", "status": "blocked", "commits": [], "summary": "Sem a lib X."}))
}

fn blocked_then_ok(extra: Value) -> Value {
    with(json!({"plan": [plan()], "execute": [blocked(), exec_ok()], "review": [approved()], "ask": [ask_out()]}), extra)
}

#[test]
fn bloqueio_retry_com_nota() {
    let t = tmp();
    let e = eng(&t, blocked_then_ok(json!({})), ON, "");
    assert!(run_with(&e, answer_when_open(&e, "1")));
    assert_eq!(result(&e, "01-a"), "ok");
    assert!(execs(&e).last().unwrap().prompt.contains("use a lib Y"));
    assert_eq!(of(&e, "ask_answer").iter().map(|x| x["action"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["retry"]);
}

#[test]
fn operador_falhou_usa_opcoes_padrao() {
    let t = tmp();
    let e = eng(&t, json!({"plan": [plan()], "execute": [blocked()], "review": [approved()], "ask": [{"_error": "fatal"}]}), ON, "");
    let ok = run_with(&e, async {
        wait_for("pergunta aberta", || open_ask(&e).is_some()).await;
        let actions: Vec<String> = open_ask(&e).unwrap()["options"].as_array().unwrap().iter().map(|o| o["action"].as_str().unwrap().to_string()).collect();
        assert_eq!(actions, ["retry", "skip", "stop"]);
        answer_when_open(&e, "2").await;
    });
    assert!(ok);
    assert_eq!(result(&e, "01-a"), "skipped");
}

#[test]
fn accept_fecha_como_ok_usuario() {
    let t = tmp();
    let mut out = ask_out();
    out["options"][2] = json!({"id": "3", "label": "Aceitar", "detail": "", "action": "accept", "note": ""});
    let e = eng(&t, json!({"plan": [plan()], "execute": [blocked()], "review": [approved()], "ask": [out]}), ON, "");
    assert!(run_with(&e, answer_when_open(&e, "3")));
    assert_eq!(result(&e, "01-a"), "ok_usuario");
}

#[test]
fn resume_com_pergunta_aberta_nao_chama_o_operador() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, blocked_then_ok(json!({})), Queue { intervene: ON, ..Default::default() });
    let e = engine(&t.path, &cfg);
    run_until(&e, || open_ask(&e).is_some());
    let e2 = reopen(&e, &cfg);
    assert!(run_with(&e2, answer_when_open(&e2, "1")));
    assert_eq!(result(&e2, "01-a"), "ok");
    assert!(!e2.fake_calls().iter().any(|c| c.name.starts_with("intervene-")));
}

// --- texto livre ---------------------------------------------------------------------------------------------------
fn res(over: Value) -> Value {
    with(json!({"sufficient": true, "reply": "ok", "option_id": "", "action": "", "note": "", "follow_up": null}), over)
}

#[test]
fn texto_livre_insuficiente_vira_nova_pergunta() {
    let t = tmp();
    let follow = json!({"question": "Pular ou parar?", "diagnosis": "d", "recommended": "1", "options": [
        {"id": "1", "label": "Pular", "detail": "", "action": "skip", "note": ""},
        {"id": "2", "label": "Parar", "detail": "", "action": "stop", "note": ""},
        {"id": "3", "label": "Tentar", "detail": "", "action": "retry", "note": ""}]});
    let s = json!({"plan": [plan()], "execute": [blocked()], "review": [approved()], "ask": [ask_out()],
                   "resolve": [res(json!({"sufficient": false, "reply": "Preciso saber mais.", "follow_up": follow}))]});
    let e = eng(&t, s, ON, "");
    let ok = run_with(&e, async {
        answer_when_open(&e, "sei lá, vê aí").await;
        wait_for("pergunta nova", || open_ask(&e).is_some_and(|a| a["question"] == "Pular ou parar?")).await;
        assert_eq!(open_ask(&e).unwrap()["reply"], "Preciso saber mais.");
        answer_when_open(&e, "1").await;
    });
    assert!(ok);
    assert_eq!(result(&e, "01-a"), "skipped");
}

#[test]
fn texto_livre_suficiente_vira_acao() {
    let t = tmp();
    let e = eng(&t, blocked_then_ok(json!({"resolve": [res(json!({"action": "retry", "note": "instale a lib X antes"}))]})), ON, "");
    assert!(run_with(&e, answer_when_open(&e, "instala a X e tenta de novo")));
    assert_eq!(result(&e, "01-a"), "ok");
    assert!(execs(&e).last().unwrap().prompt.contains("instale a lib X antes"));
}

#[test]
fn texto_livre_suficiente_no_conselho() {
    let t = tmp();
    let e = eng(&t, with(council(), json!({"resolve": [res(json!({"option_id": "c"}))]})), ON, "");
    assert!(run_with(&e, answer_when_open(&e, "vai de C, é mais simples")));
    assert_eq!(of(&e, "decision").pop().unwrap()["choice"], "c");
}

#[test]
fn espera_pelo_usuario_nao_conta_como_tempo_ativo() {
    let t = tmp();
    let e = eng(&t, blocked_then_ok(json!({})), ON, "");
    let ok = run_with(&e, async {
        wait_for("pergunta aberta", || open_ask(&e).is_some()).await;
        tokio::time::sleep(Duration::from_millis(1300)).await; // o usuário demora
        answer_when_open(&e, "1").await;
    });
    assert!(ok);
    let end = &of(&e, "task_end")[0];
    assert!(end["duration_s"].as_i64().unwrap() >= 1 && end["active_s"].as_i64().unwrap() < end["duration_s"].as_i64().unwrap());
}

// --- orçamento -----------------------------------------------------------------------------------------------------
#[test]
fn orcamento_de_tempo_pergunta_uma_vez_e_retry_segue() {
    let t = tmp();
    let s = json!({"plan": [plan()], "execute": [with(exec_ok(), json!({"_sleep": 1.2}))], "review": [approved()], "ask": [ask_out()]});
    let e = eng(&t, s, ON, "[loop]\nmax_task_time = \"1s\"\n");
    let ok = run_with(&e, async {
        wait_for("pergunta aberta", || open_ask(&e).is_some()).await;
        assert!(open_ask(&e).unwrap()["reason"].as_str().unwrap().contains("orçamento de tempo"));
        answer_when_open(&e, "1").await;
    });
    assert!(ok);
    assert_eq!(result(&e, "01-a"), "ok");
    assert_eq!(of(&e, "ask").len(), 1);
}

#[test]
fn orcamento_de_custo_sem_intervencao_encerra_falhada() {
    let t = tmp();
    let e = eng(&t, script(), "enabled = false", "[loop]\nmax_run_cost = 0.015\n"); // o fake custa US$ 0.01 por chamada
    assert!(!run(&e));
    let end = &of(&e, "task_end")[0];
    assert!(end["result"] == "failed" && end["reason"].as_str().unwrap().contains("orçamento de custo"));
}
