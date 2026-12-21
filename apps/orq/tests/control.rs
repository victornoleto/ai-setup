mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use common::*;
use orq::control::{find_task, new_task_name, parse};
use orq::engine::Engine;
use serde_json::{Value, json};

fn script() -> Value {
    json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()]})
}

fn opts(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn ctl(t: &Tmp, script: Value, tasks: &[&str]) -> Rc<Engine> {
    engine(&t.path, &make_queue_with(&t.path, script, Queue { tasks, ..Default::default() }))
}

fn apply(e: &Engine, text: &str) -> (bool, String) {
    e.apply(text, "").unwrap()
}

#[test]
fn parse_comandos() {
    assert_eq!(parse("/add revisar textos --after 02"), ("add".into(), opts(&[("after", "02")]), "revisar textos".into()));
    assert_eq!(parse("/note use X --task=3"), ("note".into(), opts(&[("task", "3")]), "use X".into()));
    assert_eq!(parse("/note --task 3 use X"), ("note".into(), opts(&[("task", "3")]), "use X".into()));
    assert_eq!(parse("texto livre").0, "");
}

/// A flag no meio do texto é texto: a nota que cita um comando chega inteira.
#[test]
fn parse_nao_come_flag_no_meio_do_texto() {
    let (cmd, flags, rest) = parse("/note rode o script com --task 3 e confira a saída");
    assert_eq!((cmd.as_str(), flags.len()), ("note", 0));
    assert_eq!(rest, "rode o script com --task 3 e confira a saída");
    let (_, flags, rest) = parse("/add use --after 2 no rebase --after 01");
    assert_eq!((flags, rest.as_str()), (opts(&[("after", "01")]), "use --after 2 no rebase"));
}

#[test]
fn nomes_de_tarefa() {
    let fs: Vec<PathBuf> = ["01-a.md", "02-b.md", "02a-c.md"].iter().map(PathBuf::from).collect();
    assert_eq!(new_task_name(&fs, "Revisar os textos do e-mail agora já", None).unwrap(), "03-revisar-os-textos-do-e.md");
    assert_eq!(new_task_name(&fs, "x", Some(&fs[1])).unwrap(), "02b-x.md");
    assert_eq!(find_task(&fs, "2").unwrap(), fs[1]);
    assert_eq!(find_task(&fs, "02a-c").unwrap(), fs[2]);
}

#[test]
fn add_skip_unskip_note() {
    let t = tmp();
    let e = ctl(&t, script(), &["01-a", "02-b", "03-c"]);
    assert_eq!(apply(&e, "/add Nova coisa --after 01"), (true, "tarefa 01a-nova-coisa criada na fila".into()));
    assert_eq!(read(e.cfg.queue_dir.join("01a-nova-coisa.md")), "Nova coisa\n");
    assert!(apply(&e, "/skip 02").0 && result(&e, "02-b") == "skipped");
    assert!(apply(&e, "/unskip 02").0 && e.s.get("02-b", "phase").is_none());
    e.s.set("03-c", "phase", json!("plan"));
    assert!(!apply(&e, "/skip 3").0);
    assert!(apply(&e, "/note use a lib X --task 03").0);
    let note = of(&e, "note").pop().unwrap();
    assert_eq!((note["text"].as_str().unwrap(), note["for_task"].as_str().unwrap()), ("use a lib X", "03-c"));
    assert!(!apply(&e, "/xyz").0);
}

#[test]
fn skip_e_add_numa_execucao() {
    let t = tmp();
    let e = ctl(&t, script(), &["01-a", "02-b", "03-c"]);
    e.s.send("/skip 02", "").unwrap();
    e.s.send("/add Tarefa extra", "").unwrap();
    assert!(run(&e));
    assert_eq!(result(&e, "02-b"), "skipped");
    assert_eq!(result(&e, "04-tarefa-extra"), "ok");
    let acks = of(&e, "control_ack");
    assert!(acks.len() == 2 && acks.iter().all(|a| a["ok"] == true));
}

#[test]
fn pause_resume_stop() {
    let t = tmp();
    let e = ctl(&t, script(), &["01-a"]);
    e.s.send("/pause", "").unwrap();
    let ok = run_with(&e, async {
        wait_for("pausa", || !notices(&e, "paused").is_empty()).await;
        assert!(e.s.get("01-a", "phase").is_none()); // parou antes de começar
        e.s.send("/stop", "").unwrap();
    });
    assert!(ok);
    assert_eq!(notices(&e, "stopped").len(), 1);
    assert!(of(&e, "run_end").is_empty());
}

#[test]
fn decisao_trocada() {
    let t = tmp();
    let s = with(script(), json!({"plan": [{"summary": "s", "questions": [question()]}, plan()], "voter:vote": [vote("a")]}));
    let e = ctl(&t, s, &["01-a", "02-b"]);
    *e.after_task.borrow_mut() = Some(Box::new(|eng, id| {
        if id == "01-a" {
            let (ok, msg) = eng.apply("/decision nome b", "").unwrap();
            assert!(ok && !msg.contains("02-b") && !msg.contains("01aa"), "{msg}");
        }
    }));
    assert!(run(&e));
    let vd = of(&e, "decision").into_iter().find(|x| x["source"] == "usuario").unwrap();
    assert_eq!((vd["choice"].as_str().unwrap(), vd["label"].as_str().unwrap(), &vd["points"]), ("b", "B", &Value::Null));
    assert_eq!(result(&e, "01a-ajuste-decisao-nome"), "ok"); // tarefa de ajuste criada e rodada
    assert!(read(&e.s.journal_path).contains("[DECISÃO DO USUÁRIO]"));
    assert!(!apply(&e, "/decision nada x").0);
}

#[test]
fn operador_propoe_sem_aplicar() {
    let t = tmp();
    let op = json!({"reply": "Pulo a 02.", "commands": ["/skip 02", "não é comando", "/ask loop"]});
    let e = ctl(&t, with(script(), json!({"operator": [op]})), &["01-a", "02-b", "03-c"]);
    e.s.send("/pause", "").unwrap();
    run_with(&e, async {
        wait_for("pausa", || !notices(&e, "paused").is_empty()).await;
        e.s.send("/ask pula a segunda", "").unwrap(); // responde mesmo pausado
        wait_for("operador", || !of(&e, "operator").is_empty()).await;
        e.s.send("/stop", "").unwrap();
    });
    let ev = &of(&e, "operator")[0];
    assert_eq!(ev["commands"], json!(["/skip 02"]));
    assert_eq!(ev["reply"], "Pulo a 02.");
    assert!(e.s.get("02-b", "result").is_none()); // nada aplicado sem confirmação
    let call = e.fake_calls().into_iter().find(|c| c.role.name == "operator").unwrap();
    assert!(call.read_only && call.prompt.contains("pula a segunda") && call.prompt.contains("`01-a` pendente"), "{}", call.prompt);
}

/// /skip emite task_end; o journal lista a pulada e o fim da fila a conta à parte.
#[test]
fn tarefa_pulada_aparece_no_journal_e_no_resumo() {
    let t = tmp();
    let e = ctl(&t, script(), &["01-a", "02-b"]);
    assert!(apply(&e, "/skip 02").0);
    let ends = of(&e, "task_end");
    assert_eq!(ends.iter().map(|x| (x["task"].as_str().unwrap(), x["result"].as_str().unwrap())).collect::<Vec<_>>(), [("02-b", "skipped")]);
    assert!(run(&e));
    let journal = read(&e.s.journal_path);
    assert!(journal.contains("| 2 | `02-b` | pulada |"), "{journal}");
    assert!(journal.contains("| 1 | [01-a](01-a/report.md) | ok |"));
    assert_eq!(of(&e, "run_end")[0]["result"], "1 tarefa(s) ok, 1 pulada(s)");
}

#[test]
fn unskip_depois_de_skip_vale_o_ultimo_fim() {
    let t = tmp();
    let e = ctl(&t, script(), &["01-a", "02-b"]);
    assert!(apply(&e, "/skip 02").0 && apply(&e, "/unskip 02").0);
    assert!(run(&e));
    let journal = read(&e.s.journal_path);
    assert!(journal.contains("| 2 | [02-b](02-b/report.md) | ok |") && !journal.split("## Resumo").nth(1).unwrap().contains("pulada"), "{journal}");
    assert_eq!(notices(&e, "control").len(), 1);
}
