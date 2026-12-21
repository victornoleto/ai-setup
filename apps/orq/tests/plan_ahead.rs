//! [plan] ahead: rascunho encadeado dos planos antes da primeira execução, aprovação com prazo, revalidação quando
//! a tarefa começa, e a edição do dono como restrição.
mod common;

use common::*;
use orq::engine::{Engine, block_on};
use orq::journal;
use serde_json::{Value, json};

const AHEAD: &str = "[plan]\nahead = true\napprove_timeout = \"0\"\n";
const TASKS: [&str; 3] = ["01-a", "02-b", "03-c"];

fn script() -> Value {
    json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()]})
}

fn queue(t: &Tmp, script: Value, tasks: &[&str], extra: &str) -> orq::config::Config {
    make_queue_with(&t.path, script, Queue { tasks, extra_toml: extra, ..Default::default() })
}

fn calls(e: &Engine, tid: &str) -> Vec<String> {
    of(e, "step").iter().filter(|x| x["task"] == tid).map(|x| x["call"].as_str().unwrap().to_string()).collect()
}

fn draft(e: &Engine) {
    assert!(matches!(block_on(e.draft_plans()), Ok(())));
}

#[test]
fn rascunha_todos_os_planos_antes_da_primeira_execucao() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, script(), &TASKS, AHEAD));
    assert!(run(&e));
    let evs = e.s.events();
    let first_start = evs.iter().position(|x| x["type"] == "task_start").unwrap();
    let drafts: Vec<&str> = evs[..first_start].iter().filter(|x| x["type"] == "plan" && x["draft"] == true).map(|x| x["task"].as_str().unwrap()).collect();
    assert_eq!(drafts, TASKS);
    assert!(TASKS.iter().all(|t| result(&e, t) == "ok"));
    // cada rascunho recebe os anteriores; a tarefa revalida na mesma sessão em vez de planejar do zero
    let p2 = read(e.s.dir.join("02-b/calls/plan-draft.prompt.md"));
    assert!(p2.contains(e.s.dir.join("01-a/plan.md").to_str().unwrap()) && !p2.split("## Seu papel").nth(1).unwrap().contains("03-c"));
    let c = calls(&e, "02-b");
    assert!(c[..2] == ["plan-draft", "plan-revalidate"] && !c.contains(&"plan".to_string()), "{c:?}");
    assert_eq!(e.s.get_str("02-b", "draft").as_deref(), Some("revalidated"));
    let revalidated: Vec<bool> = evs.iter().filter(|x| x["type"] == "plan" && x["task"] == "02-b").map(|x| x["revalidated"] == true).collect();
    assert_eq!(revalidated, [false, true]);
    assert!(of(&e, "ask").is_empty()); // approve_timeout = 0: sem pergunta
}

#[test]
fn sem_ahead_nada_muda() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, script(), &["01-a"], ""));
    assert!(run(&e));
    assert!(calls(&e, "01-a")[0] == "plan" && e.s.get("01-a", "draft").is_none());
}

#[test]
fn aprovacao_vence_o_prazo_e_a_fila_segue() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, script(), &["01-a", "02-b"], "[plan]\nahead = true\napprove_timeout = \"1s\"\n"));
    assert!(run(&e));
    let ask = &of(&e, "ask")[0];
    assert!(ask["kind"] == "plans" && ask["recommended"] == "start" && ask["question"].as_str().unwrap().contains("2 tarefa"));
    assert_eq!(of(&e, "ask_answer")[0]["action"], "timeout");
    assert!(e.s.top("open_ask").is_none_or(|a| a.is_null()) && result(&e, "02-b") == "ok");
}

#[test]
fn aprovacao_respondida_com_parar_nao_executa() {
    let t = tmp();
    let cfg = queue(&t, script(), &["01-a"], "[plan]\nahead = true\napprove_timeout = \"30m\"\n");
    let e = engine(&t.path, &cfg);
    let ok = run_with(&e, async {
        wait_for("pergunta aberta", || e.s.top("open_ask").is_some_and(|a| a.is_object())).await;
        e.s.send(&format!("/answer {} 2", e.s.top("open_ask").unwrap()["id"].as_str().unwrap()), "").unwrap();
    });
    assert!(ok);
    assert!(of(&e, "task_start").is_empty() && notices(&e, "stopped").len() == 1);
    // orq resume: os planos já foram vistos, a execução começa sem perguntar de novo
    e.s.set_top("control", json!({"paused": false, "stop": false})); // o que o `orq resume` faz
    let e2 = reopen(&e, &cfg);
    assert!(run(&e2));
    assert!(result(&e2, "01-a") == "ok" && of(&e2, "ask").len() == 1);
}

#[test]
fn duvida_do_rascunho_vai_ao_conselho_antes_da_execucao() {
    let t = tmp();
    let s = with(script(), json!({"plan": [{"summary": "s", "questions": [question()]}, plan()], "voter:vote": [vote("a")]}));
    let e = engine(&t.path, &queue(&t, s, &["01-a", "02-b"], AHEAD));
    assert!(run(&e));
    let evs = e.s.events();
    let first_start = evs.iter().position(|x| x["type"] == "task_start").unwrap();
    let decided: Vec<&str> = evs[..first_start].iter().filter(|x| x["type"] == "decision").map(|x| x["task"].as_str().unwrap()).collect();
    assert_eq!(decided, ["01-a"]);
    assert!(calls(&e, "01-a").iter().any(|c| c.starts_with("plan-update-")));
}

#[test]
fn rascunho_que_falha_volta_ao_plano_normal() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, with(script(), json!({"plan": [{"_error": "fatal"}, plan()]})), &["01-a", "02-b"], AHEAD));
    assert!(run(&e));
    assert!(result(&e, "01-a") == "ok" && result(&e, "02-b") == "ok");
    assert!(e.s.get("02-b", "draft").is_none() && calls(&e, "02-b").contains(&"plan".to_string()));
    assert!(of(&e, "notice").iter().any(|x| x["text"].as_str().unwrap().contains("rascunho")));
}

#[test]
fn edicao_do_dono_entra_na_revalidacao_como_restricao() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, script(), &["01-a", "02-b"], AHEAD));
    draft(&e);
    e.s.event("plan_edit", json!({"task": "02-b", "manual": true}));
    e.s.event("plan_edit", json!({"task": "02-b", "instruction": "use sqlite, não postgres"}));
    assert!(run(&e));
    let p = read(e.s.dir.join("02-b/calls/plan-revalidate.prompt.md"));
    assert!(p.contains("editou o plano à mão") && p.contains("use sqlite, não postgres") && p.contains("`01-a`"));
    assert!(!read(e.s.dir.join("01-a/calls/plan-revalidate.prompt.md")).contains("sqlite"));
}

#[test]
fn comando_plan_refaz_o_rascunho() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, script(), &["01-a", "02-b"], AHEAD));
    block_on(async {
        assert!(matches!(e.draft_plans().await, Ok(())));
        let (ok, msg) = e.apply("/plan 02 troque a ordem dos passos", "c1").unwrap();
        assert!(ok && msg.contains("02-b"));
        wait_for("o rascunho refeito", || calls(&e, "02-b").iter().any(|c| c.starts_with("plan-redraft-"))).await;
    });
    assert!(of(&e, "plan_edit").iter().any(|x| x["instruction"] == "troque a ordem dos passos"));
    let redraft = calls(&e, "02-b").into_iter().find(|c| c.starts_with("plan-redraft-")).unwrap();
    assert!(read(e.s.dir.join(format!("02-b/calls/{redraft}.prompt.md"))).contains("troque a ordem dos passos"));
    assert!(of(&e, "plan").iter().any(|x| x["task"] == "02-b" && x["revised"] == true));
    assert!(!e.apply("/plan 09 x", "c2").unwrap().0);
    assert!(!e.apply("/plan 02", "c3").unwrap().0);
    e.s.update_task("01-a", json!({"phase": "exec"}));
    let (ok, msg) = e.apply("/plan 01 x", "c4").unwrap();
    assert!(!ok && msg.contains("já começou"));
}

#[test]
fn comando_plan_sem_rascunho_e_recusado() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, script(), &["01-a"], ""));
    let (ok, msg) = e.apply("/plan 01 x", "c1").unwrap();
    assert!(!ok && msg.contains("rascunho"));
}

#[test]
fn journal_mostra_o_rascunho_na_tarefa() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t, script(), &["01-a"], AHEAD));
    assert!(run(&e));
    let report = read(e.s.dir.join("01-a/report.md"));
    assert!(report.contains("### Plano (rascunho)") && report.contains("### Plano (revalidado)"));
    assert!(e.s.events().iter().any(|x| journal::event_line(x).is_some_and(|l| l.contains("[PLANO · rascunho]"))));
    let labels: Vec<String> = journal::steps(&e.s.events(), "01-a").iter().map(|s| s.label.clone()).collect();
    assert!(labels[0].starts_with("plano (") && labels[1].starts_with("plano ("), "{labels:?}");
}

/// Modo assistido (o `orq "texto"`): o plano espera a aprovação do dono, sem prazo.
#[test]
fn modo_assistido_espera_a_aprovacao_sem_prazo() {
    let t = tmp();
    let cfg = queue(&t, script(), &["01-a"], "");
    let toml = cfg.queue_dir.join("orq.toml");
    std::fs::write(&toml, read(&toml).replace("[run]\n", "[run]\nmode = \"assisted\"\n")).unwrap();
    let e = engine(&t.path, &load(&cfg.queue_dir));
    let ok = run_with(&e, async {
        wait_for("pergunta aberta", || e.s.top("open_ask").is_some_and(|a| a.is_object())).await;
        let ask = e.s.top("open_ask").unwrap();
        assert!(ask["kind"] == "plans" && ask["deadline"].is_null(), "{ask}");
        assert!(of(&e, "task_start").is_empty());
        e.s.send(&format!("/answer {} 1", ask["id"].as_str().unwrap()), "").unwrap();
    });
    assert!(ok && result(&e, "01-a") == "ok");
}

// --- modo assistido (o `orq "texto"`): nada executa sem a aprovação do dono ------------------------------------------
fn assisted(t: &Tmp, script: Value) -> orq::config::Config {
    let cfg = queue(t, script, &["01-a"], "");
    let toml = cfg.queue_dir.join("orq.toml");
    std::fs::write(&toml, read(&toml).replace("[run]\n", "[run]\nmode = \"assisted\"\n")).unwrap();
    load(&cfg.queue_dir)
}

/// Espera uma pergunta aberta diferente de `previous`. → o id dela.
async fn asked(e: &Engine, previous: &str) -> String {
    wait_for("pergunta aberta", || e.s.open_ask().is_some_and(|a| a["id"] != previous)).await;
    e.s.open_ask().unwrap()["id"].as_str().unwrap().to_string()
}

async fn answer(e: &Engine, previous: &str, text: &str) -> String {
    let id = asked(e, previous).await;
    e.s.send(&format!("/answer {id} {text}"), "").unwrap();
    id
}

/// Roda o motor com o dono ao lado e o interrompe quando `side` termina: ele fica esperando uma resposta.
fn run_while(e: &Engine, side: impl Future<Output = ()>) {
    block_on(async { tokio::select! { done = e.run() => panic!("o motor terminou: {done:?}"), _ = side => {} } });
}

#[test]
fn rascunho_que_falha_no_assistido_pergunta_em_vez_de_executar() {
    let t = tmp();
    let cfg = assisted(&t, with(script(), json!({"plan": [{"_error": "fatal"}, {"_error": "fatal"}, plan()]})));
    let e = engine(&t.path, &cfg);
    // parar deixa a pergunta aberta; o resume volta a ela sem gastar outra chamada
    assert!(run_with(&e, async { answer(&e, "", "2").await; }));
    let ask = e.s.open_ask().unwrap();
    assert!(ask["kind"] == "draft" && ask["deadline"].is_null() && of(&e, "exec").is_empty(), "{ask}");
    e.s.set_top("control", json!({"paused": false, "stop": false}));
    let e2 = reopen(&e, &cfg);
    let ok = run_with(&e2, async {
        assert_eq!(asked(&e2, "").await, ask["id"].as_str().unwrap());
        assert!(e2.fake_calls().is_empty());
        let first = answer(&e2, "", "1").await;
        let second = answer(&e2, &first, "leia o README antes").await; // texto livre: tenta de novo com a nota
        let plans = asked(&e2, &second).await;
        assert!(e2.s.open_ask().unwrap()["kind"] == "plans" && of(&e2, "exec").is_empty());
        e2.s.send(&format!("/answer {plans} 1"), "").unwrap();
    });
    assert!(ok && result(&e2, "01-a") == "ok");
    let drafts: Vec<String> = e2.fake_calls().iter().filter(|c| c.name == "plan-draft").map(|c| c.prompt.clone()).collect();
    assert!(drafts.len() == 2 && drafts[1].contains("leia o README antes"));
}

#[test]
fn parar_na_aprovacao_do_assistido_pergunta_de_novo_no_resume() {
    let t = tmp();
    let cfg = assisted(&t, script());
    let e = engine(&t.path, &cfg);
    let mut first = String::new();
    assert!(run_with(&e, async { first = answer(&e, "", "2").await; }));
    e.s.set_top("control", json!({"paused": false, "stop": false}));
    let e2 = reopen(&e, &cfg);
    run_while(&e2, async { asked(&e2, &first).await; });
    assert!(of(&e2, "exec").is_empty() && e2.s.open_ask().unwrap()["kind"] == "plans");
    assert!(e2.fake_calls().is_empty()); // o rascunho é o mesmo
}

#[test]
fn texto_livre_na_aprovacao_do_assistido_refaz_o_rascunho_e_pergunta_de_novo() {
    let t = tmp();
    // o rascunho refeito traz uma dúvida: vai ao conselho antes de a pergunta voltar
    let redrafted = json!({"summary": "s2", "questions": [question()]});
    let e = engine(&t.path, &assisted(&t, with(script(), json!({"plan": [plan(), redrafted, plan()], "voter:vote": [vote("a")]}))));
    run_while(&e, async {
        let first = answer(&e, "", "não gostei, troque a abordagem").await;
        asked(&e, &first).await;
    });
    assert!(of(&e, "exec").is_empty() && e.s.open_ask().unwrap()["kind"] == "plans");
    let edit = &of(&e, "plan_edit")[0];
    assert!(edit["instruction"] == "não gostei, troque a abordagem" && edit["task"] == "01-a", "{edit}");
    let redraft = e.fake_calls().into_iter().find(|c| c.name.starts_with("plan-redraft-")).expect("não refez o rascunho");
    assert!(redraft.resume && redraft.prompt.contains("troque a abordagem"));
    assert!(of(&e, "plan").last().unwrap()["revised"] == true && of(&e, "decision").len() == 1);
}

#[test]
fn rascunho_refeito_que_falha_volta_a_pergunta() {
    let t = tmp();
    let e = engine(&t.path, &assisted(&t, with(script(), json!({"plan": [plan(), {"_error": "fatal"}]}))));
    run_while(&e, async {
        let first = answer(&e, "", "troque").await;
        asked(&e, &first).await;
    });
    assert!(of(&e, "exec").is_empty() && notices(&e, "error").iter().any(|n| n["text"].as_str().unwrap().contains("não refez o rascunho")));
}

fn revalidations(e: &Engine) -> usize {
    e.fake_calls().iter().filter(|c| c.name == "plan-revalidate").count()
}

/// Aprovado, o plano é o que você leu: nenhuma segunda chamada ao planejador o reescreve antes da execução.
#[test]
fn plano_aprovado_no_assistido_nao_e_revalidado() {
    let t = tmp();
    let e = engine(&t.path, &assisted(&t, script()));
    assert!(run_with(&e, async {
        let first = answer(&e, "", "troque a abordagem").await;
        e.s.event("plan_edit", json!({"task": "01-a", "manual": true})); // a edição à mão já está no arquivo aprovado
        answer(&e, &first, "1").await;
    }));
    assert!(result(&e, "01-a") == "ok" && revalidations(&e) == 0);
}

#[test]
fn instrucao_nao_aplicada_ao_plano_aprovado_ainda_revalida() {
    // /plan que falhou, /plan que levantou dúvida e texto da tarefa editado depois do rascunho
    for (redraft, cmd) in [(json!({"_error": "fatal"}), "/plan 01 use sqlite"), (json!({"summary": "s", "questions": [question()]}), "/plan 01 use sqlite"), (plan(), "")] {
        let t = tmp();
        let e = engine(&t.path, &assisted(&t, with(script(), json!({"plan": [plan(), redraft, plan()]}))));
        assert!(run_with(&e, async {
            let id = asked(&e, "").await;
            if cmd.is_empty() {
                e.s.notice("control", "Texto da tarefa editado pelo painel.", "01-a");
            } else {
                e.s.send(cmd, "").unwrap(); // ainda em curso quando a aprovação chega: a execução espera por ele
            }
            e.s.send(&format!("/answer {id} 1"), "").unwrap();
        }));
        assert_eq!(revalidations(&e), 1, "{cmd}");
    }
}

#[test]
fn plan_em_curso_na_aprovacao_e_aplicado_sem_revalidar() {
    let t = tmp();
    let e = engine(&t.path, &assisted(&t, with(script(), json!({"plan": [plan(), with(plan(), json!({"_sleep": 0.3}))]}))));
    assert!(run_with(&e, async {
        let id = asked(&e, "").await;
        e.s.send("/plan 01 use sqlite", "").unwrap();
        e.s.send(&format!("/answer {id} 1"), "").unwrap();
    }));
    assert!(revalidations(&e) == 0);
    let ty = types(&e);
    assert!(ty.iter().rposition(|x| x == "plan") < ty.iter().position(|x| x == "exec"));
}

#[test]
fn tarefa_que_terminou_depois_da_aprovacao_revalida_a_seguinte() {
    let t = tmp();
    let cfg = assisted(&t, script());
    std::fs::write(cfg.queue_dir.join("02-b.md"), "Tarefa 02-b").unwrap();
    let e = engine(&t.path, &cfg);
    assert!(run_with(&e, async { answer(&e, "", "1").await; }));
    let revalidated: Vec<bool> = ["01-a", "02-b"].iter().map(|t| calls(&e, t).contains(&"plan-revalidate".to_string())).collect();
    assert_eq!(revalidated, [false, true]);
}

/// `orq resume --retry` recomeça a tarefa do zero: o plano novo também espera a aprovação. O que já terminou não entra
/// na pergunta, e a instrução da tentativa anterior não reescreve o plano recém-aprovado.
#[test]
fn retry_no_assistido_pede_aprovacao_de_novo() {
    let t = tmp();
    let cfg = assisted(&t, script());
    std::fs::write(cfg.queue_dir.join("02-b.md"), "Tarefa 02-b").unwrap();
    let e = engine(&t.path, &cfg);
    assert!(run_with(&e, async {
        let first = answer(&e, "", "instrução antiga").await;
        answer(&e, &first, "1").await;
    }));
    let execs = |tid: &str| of(&e, "exec").iter().filter(|x| x["task"] == tid).count();
    assert_eq!((execs("01-a"), execs("02-b")), (1, 1));
    let finished = calls(&e, "01-a");

    struct Reap(std::process::Child);
    impl Drop for Reap {
        fn drop(&mut self) {
            let _ = self.0.kill();
        }
    }
    let state = t.path.join("state");
    // com outra instrução antes de aprovar, e aprovando direto
    for (done, texts) in [(1, vec!["outra abordagem", "1"]), (2, vec!["1"])] {
        let mut resume = Reap(std::process::Command::new(env!("CARGO_BIN_EXE_orq"))
            .args(["resume", e.s.dir.to_str().unwrap(), "--retry", "02-b", "--headless"])
            .env("XDG_STATE_HOME", &state).env("ORQ_NOTIFY_CONFIG", state.join("sem-notify.toml"))
            .env_remove("DBUS_SESSION_BUS_ADDRESS").env("DISPLAY", "")
            .stdout(std::process::Stdio::null()).spawn().unwrap());
        block_on(async {
            let mut previous = String::new();
            for text in texts {
                let id = asked(&e, &previous).await;
                assert_eq!(execs("02-b"), done); // nada executou sem a aprovação
                previous = answer(&e, &previous, text).await;
                assert_eq!(previous, id);
            }
            wait_for("fim da tarefa", || execs("02-b") > done && e.s.get("02-b", "result").is_some()).await;
        });
        assert!(resume.0.wait().unwrap().success() && result(&e, "02-b") == "ok");
    }
    assert_eq!((execs("01-a"), execs("02-b")), (1, 3));
    assert_eq!(calls(&e, "01-a"), finished);
    // a única revalidação é a da primeira tentativa, depois que a 01-a terminou
    assert_eq!(calls(&e, "02-b").iter().filter(|c| *c == "plan-revalidate").count(), 1);
}
