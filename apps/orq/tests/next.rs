//! `--next N` e o `orq run` que continua a execução da fila que não terminou.
mod common;

use std::path::Path;
use std::process::{Command, Output};

use common::*;
use orq::config::Config;
use serde_json::{Value, json};

fn queue(tmp: &Path, tasks: &[&str]) -> Config {
    let script = json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()]});
    make_queue_with(tmp, script, Queue { tasks, ..Default::default() })
}

fn ended(e: &orq::engine::Engine) -> Vec<Value> {
    of(e, "task_end").iter().map(|x| x["task"].clone()).collect()
}

fn orq(args: &[&str], state: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_orq"))
        .args(args)
        .env("XDG_STATE_HOME", state)
        .env("ORQ_NOTIFY_CONFIG", state.join("sem-notify.toml"))
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("DISPLAY", "")
        .output()
        .unwrap()
}

fn runs(cfg: &Config) -> usize {
    std::fs::read_dir(cfg.queue_dir.join("runs")).map_or(0, |d| d.count())
}

#[test]
fn next_para_depois_de_n_tarefas_e_resume_continua() {
    let t = tmp();
    let cfg = queue(&t.path, &["01-a", "02-b", "03-c"]);
    let e = engine(&t.path, &cfg);
    e.budget.set(Some(1));
    assert!(run(&e));
    assert_eq!(ended(&e), ["01-a"]);
    assert!(notices(&e, "stopped")[0]["text"].as_str().unwrap().contains("parcial"));
    let again = reopen(&e, &cfg);
    again.budget.set(Some(1));
    assert!(run(&again));
    assert_eq!(ended(&again), ["01-a", "02-b"]);
    assert!(of(&again, "run_end").is_empty());
}

#[test]
fn next_igual_ao_que_falta_termina_normal() {
    let t = tmp();
    let e = engine(&t.path, &queue(&t.path, &["01-a", "02-b"]));
    e.budget.set(Some(2));
    assert!(run(&e));
    assert_eq!(ended(&e).len(), 2);
    assert_eq!(of(&e, "run_end").len(), 1);
}

#[test]
fn next_invalido_e_recusado_sem_criar_execucao() {
    let t = tmp();
    let cfg = queue(&t.path, &["01-a"]);
    for bad in ["0", "x"] {
        assert!(!orq(&["run", cfg.queue_dir.to_str().unwrap(), "--next", bad, "--headless"], &t.path.join("state")).status.success());
    }
    assert_eq!(runs(&cfg), 0);
}

#[test]
fn run_continua_a_execucao_parada_e_comeca_outra_depois_de_terminar() {
    let t = tmp();
    let (cfg, state) = (queue(&t.path, &["01-a", "02-b"]), t.path.join("state"));
    let q = cfg.queue_dir.to_str().unwrap();
    assert!(orq(&["run", q, "--next", "1", "--headless"], &state).status.success());
    let out = orq(&["run", q, "--headless"], &state);
    assert!(out.status.success() && String::from_utf8_lossy(&out.stderr).contains("continuando"));
    assert_eq!(runs(&cfg), 1);
    std::thread::sleep(std::time::Duration::from_millis(1100)); // o run dir leva os segundos no nome
    assert!(orq(&["run", q, "--headless"], &state).status.success());
    assert_eq!(runs(&cfg), 2);
}

#[test]
fn run_com_new_comeca_do_zero() {
    let t = tmp();
    let (cfg, state) = (queue(&t.path, &["01-a", "02-b"]), t.path.join("state"));
    let q = cfg.queue_dir.to_str().unwrap();
    assert!(orq(&["run", q, "--next", "1", "--headless"], &state).status.success());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(orq(&["run", q, "--new", "--next", "1", "--headless"], &state).status.success());
    assert_eq!(runs(&cfg), 2);
}
