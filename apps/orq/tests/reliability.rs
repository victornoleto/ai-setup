//! Regressões de retomada e fronteiras do motor, sem serviços externos.
mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use common::*;
use orq::config::Role;
use orq::engine::{CallOpts, Flow, Phase, Problem, block_on, tail_lines};
use orq::harness::process::{kill_orphans, run_process};
use orq::harness::{CallRequest, codex};
use orq::store::{RunStore, registered_runs};
use orq::{council, intervene, journal, notify, view};
use serde_json::{Value, json};

fn script() -> Value {
    json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()]})
}

fn orq(args: &[&str], state: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_orq"))
        .args(args)
        .env("XDG_STATE_HOME", state)
        .env("ORQ_NOTIFY_CONFIG", state.join("sem-notify.toml"))
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("DISPLAY", "")
        .output()
        .unwrap()
}

fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

#[test]
fn retomada_recupera_id_da_chamada_interrompida() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [with(plan(), json!({"_sleep": 30})), plan()]}));
    let e = engine(&t.path, &cfg);
    let task = e.make_task(&e.task_files()[0]).unwrap();
    block_on(async {
        tokio::select! {
            _ = e.call(Some(&task), "planner", "plan", "plan", "planeje", CallOpts::default()) => panic!("a chamada terminou"),
            _ = wait_for("a chamada começar", || !e.fake_calls().is_empty()) => {}
        }
    });
    let first = e.fake_calls()[0].session_id.clone();
    assert!(first.is_some());
    let resumed = reopen(&e, &cfg);
    block_on(resumed.call(Some(&task), "planner", "plan", "plan", "planeje", CallOpts::default())).unwrap();
    assert_eq!(resumed.fake_calls()[0].session_id, first);
}

#[test]
fn lock_impede_duas_execucoes_no_mesmo_repo() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({}));
    let (a, b) = (RunStore::new(&t.path.join("a")), RunStore::new(&t.path.join("b")));
    a.create(&cfg.queue_dir, "2", true).unwrap();
    b.create(&cfg.queue_dir, "2", true).unwrap();
    {
        let _held = a.engine_lock(&[cfg.repo()]).unwrap();
        let err = b.engine_lock(&[cfg.repo()]).err().expect("segundo motor adquiriu lock");
        assert!(err.to_string().contains("rodando"), "{err}");
    }
    b.engine_lock(&[cfg.repo()]).unwrap();
}

#[test]
fn opcao_parar_preserva_pergunta_para_resume() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    let task = e.make_task(&e.task_files()[0]).unwrap();
    let p = Problem { result: "blocked".into(), reason: "impedimento".into(), phase: Phase::Exec };
    let ask = intervene::fallback_ask(&task.id, &p);
    e.s.set_top("open_ask", ask.clone());
    e.s.send(&format!("/answer {} 3", ask["id"].as_str().unwrap()), "").unwrap();
    let out = block_on(intervene::failure(&e, &task, &p, Some(ask.clone())));
    assert!(matches!(out, Err(Flow::Stop)), "{out:?}");
    assert_eq!(e.s.top("open_ask").unwrap()["id"], ask["id"]);
}

#[test]
fn stop_interrompe_espera_por_quota() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [{"_error": "limit"}, plan()]}));
    let e = engine(&t.path, &cfg);
    let started = Instant::now();
    run_with(&e, async {
        wait_for("espera do limite", || !notices(&e, "limit_wait").is_empty()).await;
        e.s.send("/stop", "").unwrap();
    });
    assert!(started.elapsed() < Duration::from_secs(5), "/stop não interrompeu a espera por quota");
    assert_eq!(e.fake_calls().len(), 1);
}

#[test]
fn retry_invalida_resultados_antigos() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    e.s.event("task_start", json!({"task": "01-a", "base": "abc", "task_file": "f"}));
    e.s.event("task_end", json!({"task": "01-a", "result": "failed", "reason": "erro antigo", "duration_s": 5}));
    e.s.event("run_end", json!({"result": "falhou", "cost": 0}));
    e.s.notice("retry", "Tarefa recomeça", "01-a");
    e.s.event("run_resume", json!({}));
    let events = e.s.events();
    assert!(!journal::render(&events).contains("**Fim:**"));
    assert!(!journal::render_task(&events, "01-a").contains("erro antigo"));
    let state = e.s.state();
    assert!(!view::header(&state, &events, &view::task_rows(&state, &events, None), false, None).contains("motor terminou"));
    e.s.event("task_start", json!({"task": "01-a", "base": "def", "task_file": "f"}));
    e.s.event("task_end", json!({"task": "01-a", "result": "ok", "reason": "corrigido", "duration_s": 8}));
    e.s.event("run_end", json!({"result": "todas ok", "cost": 1}));
    assert!(journal::render(&e.s.events()).contains("todas ok"));
    assert!(journal::render_task(&e.s.events(), "01-a").contains("corrigido"));
    assert_eq!(of(&e, "task_end").len(), 2);
}

#[test]
fn comando_reentregue_nao_duplica_efeito() {
    for command in ["/add trabalho novo", "/note instrução"] {
        let t = tmp();
        let cfg = make_queue(&t.path, json!({}));
        let e = engine(&t.path, &cfg);
        let first = e.apply(command, "cmd-1").unwrap();
        let again = reopen(&e, &cfg).apply(command, "cmd-1").unwrap();
        assert_eq!(again, first);
        assert_eq!(e.task_files().len(), if command.starts_with("/add") { 2 } else { 1 });
        assert_eq!(of(&e, "note").len(), if command.starts_with("/note") { 1 } else { 0 });
    }
}

#[test]
fn resposta_confirmada_sobrevive_a_queda() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({}));
    let e = engine(&t.path, &cfg);
    let ask = intervene::new_ask("01-a", "blocked", "exec", "q", "d", vec![], "", None);
    e.s.set_top("open_ask", ask.clone());
    let id = ask["id"].as_str().unwrap();
    e.s.send(&format!("/answer {id} 2"), "").unwrap();
    e.drain();
    assert_eq!(reopen(&e, &cfg).s.top_map("answers")[id], "2");
}

#[test]
fn custo_inclui_tentativas_com_erro() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [{"_error": "transient", "_cost": 0.4}, with(plan(), json!({"_cost": 0.6}))]}));
    let e = engine(&t.path, &cfg);
    block_on(e.call(None, "planner", "plan", "plan", "p", CallOpts::default())).unwrap();
    assert_eq!(e.s.cost(), 1.0);
}

#[test]
fn custo_desconhecido_aparece_no_painel() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [with(plan(), json!({"_cost": null}))]}));
    let e = engine(&t.path, &cfg);
    block_on(e.call(None, "planner", "plan", "plan", "p", CallOpts::default())).unwrap();
    assert!(view::header(&e.s.state(), &e.s.events(), &[], false, None).contains("parcial"));
    assert!(view::cost_lines(&e.s, "").join(" ").contains("não informado"));
}

/// Servidor HTTP de uma resposta só. → (url, o que chegou)
fn one_shot() -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let mut buf = vec![0u8; 65536];
        let mut got = String::new();
        loop {
            let n = sock.read(&mut buf).unwrap();
            got.push_str(&String::from_utf8_lossy(&buf[..n]));
            let Some(head_end) = got.find("\r\n\r\n") else { continue };
            let len: usize = got.to_lowercase().split("content-length:").nth(1).and_then(|r| r.lines().next()?.trim().parse().ok()).unwrap_or(0);
            if got.len() >= head_end + 4 + len || n == 0 {
                break;
            }
        }
        write!(sock, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").unwrap();
        got
    });
    (url, handle)
}

#[test]
fn notificacao_leva_so_o_titulo_nunca_a_mensagem() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    let (url, got) = one_shot();
    *e.notifier.borrow_mut() = Some(notify::Ntfy { server: url, topic: "dummy".into() });
    e.notify("orq fila · 04-x precisa de você", "arquivo /secret/foo.py", 3, &[]);
    let request = got.join().unwrap();
    assert!(request.contains("04-x") && request.contains("Consulte o painel"), "{request}");
    assert!(!request.contains("/secret/foo.py"));
}

#[test]
fn estado_observa_escrita_externa() {
    let t = tmp();
    let s = RunStore::new(&t.path.join("run"));
    s.create(&t.path, "2", true).unwrap();
    let mut snapshot = s.state();
    snapshot["account"] = json!("mutação local");
    assert_eq!(s.top("account").unwrap(), "2");
    RunStore::new(&s.dir).set_top("account", json!("1"));
    assert_eq!(s.top("account").unwrap(), "1");
}

#[test]
fn eventos_incompletos_so_aparecem_quando_terminam() {
    let t = tmp();
    let s = RunStore::new(&t.path.join("run"));
    s.create(&t.path, "2", true).unwrap();
    let append = |text: &str| std::fs::OpenOptions::new().append(true).open(&s.events_path).unwrap().write_all(text.as_bytes()).unwrap();
    append(r#"{"type":"note","text":"primeiro"}"#);
    assert!(s.events().is_empty());
    append("\n{\"type\":\"note\",\"text\":\"segundo\"}\n");
    assert_eq!(s.events().iter().map(|x| x["text"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["primeiro", "segundo"]);
}

/// O arquivo da tarefa foi criado e o motor caiu antes de gravar o recibo do comando: a reentrega não duplica.
#[test]
fn queda_apos_criar_tarefa_antes_do_recibo_nao_duplica() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({}));
    let e = engine(&t.path, &cfg);
    assert!(e.apply("/add nova tarefa", "cmd-crash").unwrap().0);
    let mut state = e.s.state();
    state.as_object_mut().unwrap().remove("command_results"); // o recibo não chegou ao disco
    std::fs::write(&e.s.state_path, state.to_string()).unwrap();
    let recovered = reopen(&e, &cfg);
    assert!(recovered.apply("/add nova tarefa", "cmd-crash").unwrap().0);
    assert_eq!(e.task_files().len(), 2);
}

#[test]
fn cli_run_resume_retry_com_fila_externa() {
    let t = tmp();
    let cfg = make_queue(&t.path, script());
    let (repo, config_file) = (cfg.repo(), cfg.queue_dir.join("orq.toml"));
    std::fs::write(&config_file, read(&config_file).replace(repo.to_str().unwrap(), "")).unwrap();
    let run = t.path.join("external-run");
    let state = t.path.join("state");
    let out = orq(&["run", cfg.queue_dir.to_str().unwrap(), "--repo", repo.to_str().unwrap(), "--run-dir", run.to_str().unwrap(), "--headless"], &state);
    assert!(out.status.success(), "{}", text(&out.stderr));
    // A fila foi editada depois da criação; resume usa o snapshot original.
    std::fs::write(&config_file, "[run]\nrepo=\"/repo-inexistente\"\n").unwrap();
    let out = orq(&["resume", run.to_str().unwrap(), "--retry", "01-a", "--headless"], &state);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let s = RunStore::new(&run);
    assert_eq!(read(repo.join("a.txt")), "a\na\n");
    assert_eq!(s.get_str("01-a", "result").as_deref(), Some("ok"));
    let archived: Vec<PathBuf> = std::fs::read_dir(&run).unwrap().flatten().map(|d| d.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("01-a.tentativa-")).collect();
    assert!(archived.len() == 1 && archived[0].join("report.md").exists());
    assert_eq!(journal::current_events(&s.events()).iter().filter(|e| e["type"] == "task_end").count(), 1);
    assert!(read(&s.journal_path).contains("Tentativas anteriores"));
}

#[test]
fn resume_legado_recupera_repo_do_evento() {
    let t = tmp();
    let cfg = make_queue(&t.path, script());
    let e = engine(&t.path, &cfg);
    e.s.set_top("config", Value::Null);
    let config_file = cfg.queue_dir.join("orq.toml");
    std::fs::write(&config_file, format!("{}\n[run]\nrepo=\"/outro\"\n[intervene]\nenabled = false\n", roles_fake())).unwrap();
    let out = orq(&["resume", e.s.dir.to_str().unwrap(), "--headless"], &t.path.join("state"));
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(read(cfg.repo().join("a.txt")), "a\n");
}

#[test]
fn journal_retry_mantem_tabela_contigua() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    e.s.event("notice", json!({"kind": "retry", "task": "01-a", "text": "retry", "archive": "01-a.old"}));
    e.s.event("task_start", json!({"task": "01-a", "base": "abc", "task_file": "f"}));
    e.s.event("run_end", json!({"result": "ok", "cost": 0, "cost_unknown": 1}));
    let md = journal::render(&e.s.events());
    let lines: Vec<&str> = md.lines().collect();
    let idx = lines.iter().position(|l| *l == "|---|---|---|---|---|---|---|---|").unwrap();
    assert!(lines[idx + 1].starts_with("| 1 |"));
}

fn request(t: &Tmp, harness: &str, read_only: bool, resume: bool) -> CallRequest {
    CallRequest {
        role: Role { name: "operator".into(), harness: harness.into(), model: "test".into(), effort: "low".into(), account: "1".into(), count: 1, sandbox: "off".into() },
        name: "call".into(), prompt: "p".into(), schema: json!({}), cwd: t.path.clone(), calls_dir: t.path.clone(), read_only,
        session_id: Some("thread-1".into()), resume, timeout: 10.0, env: Vec::new(), account_dir: None, thinking: false, sandbox: false, children_dir: None,
    }
}

#[test]
fn codex_resume_preserva_somente_leitura() {
    let t = tmp();
    let argv = codex::argv(&request(&t, "codex", true, true), "schema.json");
    assert!(!argv.contains(&"--dangerously-bypass-approvals-and-sandbox".to_string()));
    assert!(argv.contains(&"sandbox_mode=\"read-only\"".to_string()));
}

#[test]
fn conselho_exige_maioria_absoluta() {
    let votes: Vec<Value> = "aabcd".chars().map(|v| json!({"option_id": v.to_string()})).collect();
    assert_eq!(council::tally(&votes, 5), None);
}

#[test]
fn inbox_so_avanca_depois_da_confirmacao() {
    let t = tmp();
    let s = RunStore::new(&t.path.join("run"));
    s.create(&t.path, "2", true).unwrap();
    let first = s.send("/note primeira", "").unwrap();
    let second = s.send("/note segunda", "").unwrap();
    assert_eq!(s.take_inbox(), [first.clone(), second.clone()]);
    assert_eq!(RunStore::new(&s.dir).take_inbox(), [first.clone(), second.clone()]);
    s.ack_inbox(&first);
    assert_eq!(RunStore::new(&s.dir).take_inbox(), [second]);
}

fn alive(pid: i64) -> bool {
    // um zumbi ainda responde ao sinal 0: vale o estado em /proc
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.rsplit(") ").next().unwrap_or("").starts_with('Z'))
}

fn argv(script: &str) -> Vec<String> {
    vec!["sh".into(), "-c".into(), script.into()]
}

#[test]
fn cancelamento_encerra_processo_que_ignora_term() {
    let t = tmp();
    let pid = std::cell::Cell::new(0i64);
    block_on(async {
        let mut on_json = |ev: &Value| pid.set(ev["pid"].as_i64().unwrap());
        let raw = t.path.join("raw");
        let child = argv("trap '' TERM; echo \"{\\\"pid\\\": $$}\"; sleep 30 & wait");
        tokio::select! {
            _ = run_process(&child, None, &t.path, &[], 10.0, &raw, None, &mut on_json) => panic!("o processo terminou"),
            _ = wait_for("o processo subir", || pid.get() != 0) => {}
        }
    });
    std::thread::sleep(Duration::from_millis(1500)); // TERM, e o KILL um segundo depois
    assert!(!alive(pid.get()));
}

#[test]
fn cli_que_nao_inicia_vira_erro_e_nao_derruba_o_motor() {
    let t = tmp();
    let exit = block_on(run_process(&["/nao/existe/cli".to_string()], None, &t.path, &[], 5.0, &t.path.join("x.jsonl"), None, &mut |_| {}));
    assert!(exit.code == 127 && !exit.timed_out && exit.stderr.contains("/nao/existe/cli"), "{}", exit.stderr);
}

/// O CLI morre antes de ler o prompt: a escrita no stdin falha e isso é erro da chamada, não do motor.
#[test]
fn cli_que_morre_sem_ler_o_stdin_vira_erro_da_chamada() {
    let t = tmp();
    let prompt = "x".repeat(4 * 1024 * 1024); // maior que o buffer do pipe
    let exit = block_on(run_process(&argv("exit 3"), Some(&prompt), &t.path, &[], 10.0, &t.path.join("x.jsonl"), None, &mut |_| {}));
    assert!(exit.code == 3 && !exit.timed_out);
}

/// Um neto em background segura o stdout aberto depois de o CLI sair: a chamada termina mesmo assim.
#[test]
fn neto_que_segura_o_stdout_nao_trava_a_chamada() {
    let t = tmp();
    let started = Instant::now();
    let mut lines = 0;
    let exit = block_on(run_process(&argv("sleep 60 & echo '{\"ok\": 1}'"), None, &t.path, &[], 30.0, &t.path.join("x.jsonl"), None, &mut |_| lines += 1));
    assert!(exit.code == 0 && !exit.timed_out);
    assert_eq!(lines, 1);
    assert!(started.elapsed() < Duration::from_secs(10), "esperou o neto: {:?}", started.elapsed());
}

/// Motor morto com kill -9 deixa o harness vivo; o próximo motor do mesmo run dir encerra o grupo.
#[test]
fn orfao_de_execucao_anterior_e_encerrado() {
    use std::os::unix::process::CommandExt;
    let t = tmp();
    let mut child = Command::new("sleep").arg("300").process_group(0).spawn().unwrap();
    let dir = t.path.join("children");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(child.id().to_string()), "").unwrap();
    std::fs::write(dir.join("999999999"), "").unwrap(); // grupo que já não existe: só some o marcador
    assert_eq!(kill_orphans(&dir), 1);
    assert!(!child.wait().unwrap().success());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

#[test]
fn diff_ao_vivo_usa_o_repo_da_tarefa() {
    let t = tmp();
    let mut repos = Vec::new();
    for name in ["principal", "outro"] {
        let r = t.path.join(name);
        std::fs::create_dir_all(&r).unwrap();
        git(&r, &["init", "-q"]);
        std::fs::write(r.join("a.txt"), "a\n").unwrap();
        git(&r, &["add", "-A"]);
        git(&r, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "i"]);
        let head = git(&r, &["rev-parse", "HEAD"]);
        repos.push((r, head));
    }
    std::fs::write(repos[1].0.join("a.txt"), "a\nb\nc\n").unwrap();
    let state = json!({"config": {"run": {"repo": repos[0].0}}});
    let events = vec![json!({"type": "task_start", "task": "01-a", "repo": repos[1].0, "base": repos[1].1})];
    assert_eq!(view::task_diff(&state, &events, "01-a").unwrap().add, 2);
}

#[test]
fn run_sem_arquivo_de_regras_falha_antes_de_criar_o_run_dir() {
    let t = tmp();
    let cfg = make_queue(&t.path, script());
    let toml = cfg.queue_dir.join("orq.toml");
    std::fs::write(&toml, read(&toml).replace("[run]\n", "[run]\nrules_file = \"nao-existe.md\"\n")).unwrap();
    let run = t.path.join("run-x");
    let out = orq(&["run", cfg.queue_dir.to_str().unwrap(), "--run-dir", run.to_str().unwrap(), "--headless"], &t.path.join("state"));
    assert!(!out.status.success());
    assert!(!run.exists());
}

#[test]
fn registro_de_execucoes_e_comandos_sem_run_dir() {
    let t = tmp();
    let state = t.path.join("state");
    let cfg = make_queue(&t.path, script());
    let queue = cfg.queue_dir.to_str().unwrap();
    let (old, new) = (t.path.join("antiga"), t.path.join("nova"));
    let out = orq(&["run", queue, "--run-dir", new.to_str().unwrap(), "--headless"], &state);
    assert!(out.status.success(), "{}", text(&out.stderr));
    // uma execução que parou no começo: criada pela CLI e interrompida pela árvore suja
    std::fs::write(cfg.repo().join("sujo.txt"), "x").unwrap();
    orq(&["run", queue, "--run-dir", old.to_str().unwrap(), "--headless"], &state);
    let out = orq(&["runs"], &state);
    let listing = text(&out.stdout);
    let lines: Vec<&str> = listing.lines().collect();
    assert!(lines[1].starts_with("terminou") && lines[1].ends_with(old.to_str().unwrap()), "{listing}");
    assert!(lines[2].starts_with("terminou") && lines[2].contains("1/1") && lines[2].contains(" fila "), "{listing}");
    let out = orq(&["status"], &state); // sem run dir: a mais recente (nenhuma viva)
    assert!(text(&out.stderr).contains(old.to_str().unwrap()) && text(&out.stdout).contains("motor: parado"));
    std::fs::remove_file(old.join("state.json")).unwrap(); // run dir apagado some da lista
    let out = orq(&["send", "/pause"], &state);
    assert!(out.status.success() && text(&out.stdout).contains("caixa de entrada"));
    assert_eq!(RunStore::new(&new).take_inbox().last().unwrap()["text"], "/pause");
    let _ = registered_runs(1);
}

// --- correções que entraram no porte ----------------------------------------------------------------------------
/// Esperar o limite de uso não gasta as tentativas de erro transitório: são contadores separados.
#[test]
fn espera_de_limite_nao_gasta_as_tentativas_de_erro_transitorio() {
    let t = tmp();
    let limit = json!({"_error": "limit"});
    let transient = json!({"_error": "transient"});
    let seq = json!([limit, limit, transient, transient, transient, transient, plan()]);
    let cfg = make_queue_with(&t.path, json!({"plan": seq}), Queue { extra_toml: "[time]\nlimit_poll = \"0s\"\n", ..Default::default() });
    let e = engine(&t.path, &cfg);
    let (out, _) = block_on(e.call(None, "planner", "plan", "plan", "p", CallOpts::default())).unwrap();
    assert!(out.is_some(), "a chamada desistiu antes da 4ª nova tentativa");
    assert_eq!(e.fake_calls().len(), 7);
}

/// A nova tentativa aparece no histórico da tarefa, não só no log geral.
#[test]
fn nova_tentativa_aparece_no_historico_da_tarefa() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [{"_error": "transient"}, plan()], "execute": [exec_ok()], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert!(read(e.s.dir.join("01-a/activity.log")).contains("erro transitório"));
}

/// Votos inválidos são refeitos ao mesmo tempo, não um depois do outro.
#[test]
fn votos_invalidos_sao_refeitos_em_paralelo() {
    let t = tmp();
    let bad = json!({"option_id": "nao-existe", "rationale": "x"});
    let slow = with(vote("a"), json!({"_sleep": 0.6}));
    let cfg = make_queue(&t.path, json!({"plan": [{"summary": "s", "questions": [question()]}, plan()], "execute": [exec_ok()], "review": [approved()],
                                         "voter:vote": [bad, bad, bad, slow]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let council = of(&e, "step").into_iter().find(|s| s["role"] == "council").unwrap();
    assert_eq!(of(&e, "decision")[0]["points"], 3);
    assert!(council["duration_s"].as_f64().unwrap() < 1.5, "em série levaria 1,8 s: {council}");
}

#[test]
fn fim_do_log_sem_ler_o_arquivo_inteiro() {
    let t = tmp();
    let log = t.path.join("verify.log");
    let body: String = (1..=50_000).map(|i| format!("linha {i}\n")).collect();
    std::fs::write(&log, body).unwrap();
    assert_eq!(tail_lines(&log, 2), ["linha 49999", "linha 50000"]);
    assert!(tail_lines(&t.path.join("nao-existe.log"), 5).is_empty());
}

// --- estado e eventos que não abrem ou não gravam ------------------------------------------------------------------
fn truncate(path: &std::path::Path) -> String {
    let text = read(path);
    let half = text[..text.len() / 2].to_string();
    std::fs::write(path, &half).unwrap();
    half
}

/// O state.json existe e não abre como JSON: ninguém grava por cima, nem o motor nem o painel.
#[test]
fn estado_ilegivel_nao_e_sobrescrito() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    e.s.set("01-a", "phase", json!("review"));
    let broken = truncate(&e.s.state_path);
    let mut app = orq::tui::app::App::new(&e.s.dir, false);
    app.refresh();
    e.s.set_top("x", json!(1));
    let err = e.s.healthy().unwrap_err().to_string();
    assert!(err.contains("state.json") && err.contains("JSON"), "{err}");
    assert_eq!(read(&e.s.state_path), broken);
    // arquivo que não existe continua valendo como estado vazio
    let s = RunStore::new(&t.path.join("nova"));
    assert!(s.healthy().is_ok() && s.top("queue").is_none());
}

#[test]
fn resume_com_estado_ilegivel_nao_recomeca_a_tarefa() {
    let t = tmp();
    let cfg = make_queue(&t.path, script());
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let broken = truncate(&e.s.state_path);
    assert!(block_on(reopen(&e, &cfg).run()).is_err());
    assert_eq!(read(cfg.repo().join("a.txt")), "a\n"); // a tarefa pronta não rodou de novo
    let out = orq(&["resume", e.s.dir.to_str().unwrap(), "--headless"], &t.path.join("s"));
    assert!(!out.status.success() && text(&out.stderr).contains("não abre como JSON"), "{}", text(&out.stderr));
    assert_eq!(read(&e.s.state_path), broken);
}

#[test]
fn evento_que_nao_grava_para_o_motor() {
    use std::os::unix::fs::PermissionsExt;
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    std::fs::set_permissions(&e.s.events_path, std::fs::Permissions::from_mode(0o444)).unwrap();
    let done = block_on(e.run());
    assert!(done.is_err(), "terminou {done:?} com {} evento(s) gravado(s)", e.s.events().len());
}

/// O journal é derivado do events.jsonl: falha ao refazê-lo é só aviso.
#[test]
fn journal_que_nao_grava_e_so_aviso() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    std::fs::remove_file(&e.s.journal_path).unwrap();
    std::fs::create_dir_all(e.s.journal_path.join("ocupado")).unwrap(); // o rename por cima falha
    assert!(run(&e));
    assert!(read(&e.s.log_path).contains("aviso: falha ao"));
}

/// Esperando o dono também é ponto seguro: a pergunta que não foi gravada nunca seria respondida.
#[test]
fn espera_pela_resposta_para_se_a_gravacao_falha() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    std::fs::remove_file(&e.s.events_path).unwrap();
    std::fs::create_dir(&e.s.events_path).unwrap();
    let mut ask = intervene::new_ask("01-a", "failed", "exec", "E agora?", "d", vec![], "", None);
    let out = block_on(async { tokio::time::timeout(Duration::from_secs(3), intervene::wait(&e, &mut ask)).await });
    assert!(matches!(out, Ok(Err(Flow::Fatal(_)))), "{out:?}");
}

// --- o stream do processo --------------------------------------------------------------------------------------------
fn json_lines(t: &Tmp, script: &str) -> (usize, String, orq::harness::process::Exit) {
    let (mut seen, raw) = (0, t.path.join("raw"));
    let exit = block_on(run_process(&argv(script), None, &t.path, &[], 10.0, &raw, None, &mut |_| seen += 1));
    (seen, read(&raw), exit)
}

#[test]
fn ultima_linha_sem_quebra_nao_se_perde() {
    let t = tmp();
    // com um neto segurando o stdout, a perda era certa; sem ele, 1 em 20
    let (seen, raw, _) = json_lines(&t, "sleep 30 & printf '{\"ok\": 1}'; sleep 0.2");
    assert!(seen == 1 && raw == "{\"ok\": 1}", "vistos {seen}, no disco: {raw:?}");
    let seen: usize = (0..60).map(|_| json_lines(&t, "printf '{\"ok\": 1}'").0).sum();
    assert_eq!(seen, 60);
}

#[test]
fn stream_que_nao_grava_encerra_a_chamada_com_erro() {
    let t = tmp();
    std::os::unix::fs::symlink("/dev/full", t.path.join("raw")).unwrap(); // toda gravação falha com ENOSPC
    let started = Instant::now();
    for script in ["echo '{\"a\":1}'", "echo '{\"a\":1}'; sleep 30", "printf '{\"a\":1}'"] {
        let exit = block_on(run_process(&argv(script), None, &t.path, &[], 60.0, &t.path.join("raw"), None, &mut |_| {}));
        assert!(exit.code != 0 && !exit.timed_out && exit.stderr.contains("gravar o stream"), "{script}: código {}, {:?}", exit.code, exit.stderr);
    }
    assert!(started.elapsed() < Duration::from_secs(10)); // o grupo foi encerrado
}

/// Motor morto no meio de um append: o evento seguinte não cola na linha cortada.
#[test]
fn linha_cortada_nao_engole_o_evento_seguinte() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    std::fs::OpenOptions::new().append(true).open(&e.s.events_path).unwrap().write_all(b"{\"type\": \"no").unwrap();
    let s = RunStore::new(&e.s.dir);
    s.event("run_resume", json!({}));
    s.event("note", json!({"text": "n"}));
    assert_eq!(types(&e), ["run_start", "run_resume", "note"]);
    assert_eq!(read(&s.events_path).lines().count(), 4); // sem linha em branco a mais
}

#[test]
fn orfao_que_ignora_term_recebe_kill() {
    use std::os::unix::process::CommandExt;
    let t = tmp();
    let dir = t.path.join("children");
    std::fs::create_dir(&dir).unwrap();
    let mut child = Command::new("sh").args(["-c", "trap '' TERM; touch pronto; while :; do sleep 0.1; done"]).current_dir(&t.path).process_group(0).spawn().unwrap();
    block_on(wait_for("o órfão subir", || t.path.join("pronto").exists()));
    std::fs::write(dir.join(child.id().to_string()), "").unwrap();
    assert_eq!(kill_orphans(&dir), 1);
    orq::harness::process::settle(); // o que o motor faz antes de sair
    std::thread::sleep(Duration::from_millis(100));
    let alive = child.try_wait().unwrap().is_none();
    let _ = child.kill();
    let _ = child.wait();
    assert!(!alive);
}

#[test]
fn custo_que_nao_grava_para_o_motor() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    let lock = e.s.dir.join("events.lock");
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir(&lock).unwrap(); // a trava não abre
    e.s.add_cost(Some(1.0), "01-a", "planner");
    assert!(e.s.healthy().is_err());
}

/// A narração morta com o motor não deixa sessão para trás: a primeira depois do `resume` é nova.
#[test]
fn narracao_abortada_nao_e_retomada() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"narrate": [{"narrative": "n", "_sleep": 30}, {"narrative": "n"}]}));
    let narrate = |e: &std::rc::Rc<orq::engine::Engine>, until: &str| {
        block_on(async {
            assert!(e.launch_narration("01-a"));
            match until {
                "começar" => wait_for(until, || !e.fake_calls().is_empty()).await,
                _ => wait_for(until, || e.s.dir.join("01-a/narrative.md").exists()).await,
            }
        });
        e.fake_calls().remove(0)
    };
    let e = engine(&t.path, &cfg);
    // o que uma versão anterior deixou no state.json também não conta
    e.s.set_top("active_calls", json!({"01-a:narrator:narrate": {"sid": "velha", "resume": true, "account": "1"}}));
    let first = narrate(&e, "começar");
    let second = narrate(&reopen(&e, &cfg), "terminar");
    assert!(!first.resume && !second.resume && first.session_id != second.session_id, "{:?} {:?}", first.session_id, second.session_id);
}

// --- cobertura: linha de comando, sinal e ntfy ------------------------------------------------------------------------
#[test]
fn run_dir_tem_segundos_no_nome() {
    let t = tmp();
    let cfg = make_queue(&t.path, script());
    let queue = cfg.queue_dir.to_str().unwrap();
    for _ in 0..2 {
        assert!(orq(&["run", queue, "--headless"], &t.path.join("s")).status.success());
        std::thread::sleep(Duration::from_millis(1100));
    }
    let names: Vec<String> = std::fs::read_dir(cfg.queue_dir.join("runs")).unwrap().flatten().map(|d| d.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.len() == 2 && names.iter().all(|n| n.len() == "2026-01-01-000000".len()), "{names:?}");
}

#[test]
fn resposta_pelo_ntfy() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    let mut ask = intervene::new_ask("01-a", "failed", "exec", "E agora?", "d", vec![json!({"id": "a", "label": "A", "action": "retry", "note": ""})], "a", None);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = format!("http://{}", listener.local_addr().unwrap());
    let body = format!("{}\n", json!({"id": "m9", "event": "message", "message": format!("{} 1", ask["id"].as_str().unwrap())}));
    std::thread::spawn(move || {
        for sock in listener.incoming() {
            let mut sock = sock.unwrap();
            let _ = sock.read(&mut [0; 4096]);
            let _ = write!(sock, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    *e.notifier.borrow_mut() = Some(notify::Ntfy { server, topic: "t".into() });
    let answer = block_on(async { tokio::time::timeout(Duration::from_secs(5), intervene::wait(&e, &mut ask)).await }).unwrap().unwrap();
    assert!(answer.as_deref() == Some("1") && ask["since"] == "m9");
    assert!(of(&e, "control_ack").iter().any(|a| a["source"] == "ntfy"));
}

#[test]
fn motor_que_nao_sobe_nao_abre_o_painel() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, script()));
    // `script` dá um terminal ao orq: sem um, ele rodaria em primeiro plano
    let command = format!("{} resume {} --retry nao-existe", env!("CARGO_BIN_EXE_orq"), e.s.dir.display());
    let out = Command::new("script").args(["-qec", &command, "/dev/null"]).stdin(std::process::Stdio::null())
        .env("XDG_STATE_HOME", t.path.join("s")).env("ORQ_NOTIFY_CONFIG", t.path.join("n")).output().unwrap();
    let shown = text(&out.stdout);
    assert!(!out.status.success() && shown.contains("o motor não subiu") && shown.contains("--retry exige"), "{shown}");
}

#[test]
fn notify_test_sem_configuracao_diz_o_que_rodar() {
    let t = tmp();
    let out = orq(&["notify", "test"], &t.path);
    assert!(!out.status.success() && text(&out.stderr).contains("orq notify setup"));
}

#[test]
fn sinal_no_meio_da_verificacao_encerra_o_filho_e_guarda_a_fase() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, script(), Queue { extra_toml: "[verify]\ncommand = \"trap '' TERM; echo $$ > ../pid; sleep 20\"\n", ..Default::default() });
    let run_dir = t.path.join("r");
    let mut child = Command::new(env!("CARGO_BIN_EXE_orq"))
        .args(["run", cfg.queue_dir.to_str().unwrap(), "--run-dir", run_dir.to_str().unwrap(), "--headless"])
        .env("XDG_STATE_HOME", t.path.join("s")).env("ORQ_NOTIFY_CONFIG", t.path.join("n")).env_remove("DBUS_SESSION_BUS_ADDRESS").env("DISPLAY", "")
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let pid_file = t.path.join("pid");
    block_on(wait_for("a verificação subir", || std::fs::read_to_string(&pid_file).is_ok_and(|p| p.ends_with('\n'))));
    assert!(Command::new("kill").args(["-TERM", &child.id().to_string()]).status().unwrap().success());
    assert_eq!(child.wait().unwrap().code(), Some(130));
    assert!(!alive(read(&pid_file).trim().parse().unwrap()));
    let s = RunStore::new(&run_dir);
    assert_eq!(s.get_str("01-a", "phase").as_deref(), Some("verify"));
    assert!(s.events().iter().any(|x| x["kind"] == "interrupted") && !s.pid_path.exists());
    assert_eq!(std::fs::read_dir(run_dir.join("children")).unwrap().count(), 0);
}
