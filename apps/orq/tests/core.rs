mod common;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use orq::config::{self, Flags};
use orq::store::{RunStore, read_jsonl};
use orq::{context, journal, notify};
use serde_json::{Value, json};

fn events() -> Vec<Value> {
    read_jsonl(&common::fixtures().join("events.jsonl"))
}

fn no_env() -> HashMap<String, String> {
    HashMap::new()
}

#[test]
fn journal_igual_ao_esperado() {
    let expected = std::fs::read_to_string(common::fixtures().join("journal.expected.md")).unwrap();
    assert_eq!(journal::render(&events()), expected);
}

#[test]
fn journal_etiquetas() {
    let ev = events();
    let md = journal::render(&ev);
    assert_eq!(md.matches("- **[FALHOU]** [02-dificil]").count(), 1);
    assert!(md.contains("DECISÃO 2,5 pts"));
    assert_eq!(md.matches("### [0").count(), 2); // uma entrada curta por tarefa, com link para o report
    assert!(["01-hello", "02-dificil"].iter().any(|t| journal::render_task(&ev, t).contains("md \\| é melhor")));
    assert!(journal::render_task(&ev, "02-dificil").starts_with("# 02-dificil — **FALHOU**"));
}

#[test]
fn event_line_sem_cor() {
    let lines: Vec<String> = events().iter().filter_map(journal::event_line).collect();
    assert!(lines.iter().any(|l| l.starts_with("[DECISÃO 2 pts]")));
    assert!(lines.iter().any(|l| l.starts_with("✗ 02-dificil terminou: FALHOU")));
}

#[test]
fn duracao() {
    for (v, s) in [("4h", 14400), ("30m", 1800), ("90s", 90), ("120", 120)] {
        assert_eq!(config::parse_duration(v).unwrap(), s);
    }
    assert!(config::parse_duration("1d").is_err());
    assert!(config::parse_duration("").is_err());
}

#[test]
fn queue_conf_legado() {
    let tmp = tempfile::tempdir().unwrap();
    common::git_init(tmp.path());
    let q = tmp.path().join("fila");
    std::fs::create_dir_all(&q).unwrap();
    std::fs::write(q.join("01-a.md"), "x").unwrap();
    std::fs::write(q.join("regras.md"), "regra").unwrap();
    std::fs::write(q.join("queue.conf"), "# c\nORQ_RULES_FILE=regras.md\nORQ_ACCOUNT=1\nORQ_EXECUTOR_MODEL=\"claude-x\"\nORQ_VOTERS=5\n").unwrap();
    let c = config::load(Some(&q), &Flags::default(), Some(&no_env())).unwrap();
    assert_eq!(c.rules_text().unwrap(), "regra");
    assert_eq!(c.roles["planner"].account, "1");
    assert_eq!(c.roles["executor"].model, "claude-x");
    assert_eq!(c.voters(), 5);
    assert_eq!(c.repo(), tmp.path().canonicalize().unwrap());
}

#[test]
fn camadas_toml_env_flag() {
    let tmp = tempfile::tempdir().unwrap();
    common::git_init(tmp.path());
    let act = tmp.path().join("atividade");
    std::fs::create_dir_all(act.join("orq")).unwrap();
    std::fs::write(act.join("orq/orq.toml"), "[roles.executor]\nharness = \"codex\"\nmodel = \"gpt-x\"\n").unwrap();
    let q = config::resolve_queue_dir(&act);
    assert_eq!(q, act.canonicalize().unwrap().join("orq"));
    let env = HashMap::from([("ORQ_MAX_CYCLES".to_string(), "7".to_string())]);
    let c = config::load(Some(&q), &Flags { account: Some("1".into()), repo: None }, Some(&env)).unwrap();
    assert_eq!(c.roles["executor"].harness, "codex");
    assert_eq!(c.roles["executor"].effort, "medium");
    assert_eq!(c.max_cycles(), 7);
    assert_eq!(c.roles["planner"].account, "1");
    assert_eq!(c.roles["narrator"].harness, "claude");
}

#[test]
fn atividade_com_documentos_numerados_usa_a_fila_orq() {
    let tmp = tempfile::tempdir().unwrap();
    let act = tmp.path().canonicalize().unwrap().join("atividade");
    std::fs::create_dir_all(act.join("orq")).unwrap();
    std::fs::write(act.join("00-contexto.md"), "doc da atividade, não é tarefa").unwrap();
    std::fs::write(act.join("orq/orq.toml"), "").unwrap();
    std::fs::write(act.join("orq/01-tarefa.md"), "tarefa").unwrap();
    assert_eq!(config::resolve_queue_dir(&act), act.join("orq"));
    assert_eq!(config::resolve_queue_dir(&act.join("orq")), act.join("orq"));
}

#[test]
fn harness_invalido() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("orq.toml"), "[roles.voter]\nharness = \"gpt\"\n").unwrap();
    let err = config::load(Some(tmp.path()), &Flags::default(), Some(&no_env())).unwrap_err();
    assert!(err.to_string().contains("harness 'gpt' desconhecido"), "{err}");
}

#[test]
fn execucao_antiga_sem_narrador_ganha_o_padrao() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("orq.toml"), "").unwrap();
    let c = config::load(Some(tmp.path()), &Flags::default(), Some(&no_env())).unwrap();
    let mut raw = c.raw.clone();
    raw["roles"].as_object_mut().unwrap().remove("narrator");
    let old = config::from_raw(raw, tmp.path()).unwrap();
    assert_eq!(old.roles["narrator"], c.roles["narrator"]);
}

#[test]
fn tarefa_com_repositorio_e_verificacao_proprios() {
    let tmp = tempfile::tempdir().unwrap();
    let q = tmp.path().canonicalize().unwrap();
    std::fs::create_dir_all(q.join("outro")).unwrap();
    std::fs::write(q.join("orq.toml"), "[verify]\ncommand = \"make a\"\n[tasks.02-b]\nrepo = \"outro\"\n[tasks.02-b.verify]\ncommand = \"make b\"\n").unwrap();
    let c = config::load(Some(&q), &Flags { account: None, repo: Some(q.to_string_lossy().into()) }, Some(&no_env())).unwrap();
    assert_eq!(c.task_config("02-b").repo(), q.join("outro"));
    assert_eq!(c.task_config("02-b").verify_command(), "make b");
    assert_eq!(c.task_config("01-a").verify_command(), "make a");
    assert_eq!(c.repos(), vec![q.clone(), q.join("outro")]);
    std::fs::write(q.join("orq.toml"), "[tasks.x]\nrepo = \"outro\"\n").unwrap();
    assert!(config::load(Some(&q), &Flags::default(), Some(&no_env())).is_err());
}

#[test]
fn store_evento_estado_inbox() {
    common::isolate();
    let tmp = tempfile::tempdir().unwrap();
    let s = RunStore::new(&tmp.path().join("run"));
    s.create(tmp.path(), "2", true).unwrap();
    assert!(s.create(tmp.path(), "2", true).is_err());
    s.event("run_start", json!({"queue": "q", "repo": "/r", "max_cycles": 3}));
    s.event("task_start", json!({"task": "01-a", "base": "abc", "task_file": "f"}));
    assert!(std::fs::read_to_string(s.dir.join("journal.md")).unwrap().starts_with("# orq — q"));
    s.set("01-a", "phase", json!("plan"));
    assert_eq!(s.get_str("01-a", "phase").as_deref(), Some("plan"));
    assert_eq!(s.get("01-a", "x"), None);
    s.send("/note oi", "t").unwrap();
    s.send("/pause", "t").unwrap();
    let pending = s.take_inbox();
    assert_eq!(pending.iter().map(|c| c["text"].as_str().unwrap()).collect::<Vec<_>>(), ["/note oi", "/pause"]);
    for cmd in &pending {
        s.ack_inbox(cmd);
    }
    assert!(s.take_inbox().is_empty());
    s.add_cost(Some(1.5), "", "");
    s.add_cost(Some(0.25), "01-a", "planner");
    s.add_cost(None, "01-a", "planner");
    assert_eq!(s.cost(), 1.75);
    assert_eq!(s.cost_by()["01-a"]["planner"], json!(0.25));
    assert_eq!(s.unknown_costs(), 1);
    assert!(std::fs::read_to_string(&s.log_path).unwrap().contains("01-a começou"));
    assert_eq!(std::fs::metadata(&s.dir).unwrap().permissions().mode() & 0o777, 0o700);
    // outro processo (outra instância) enxerga o que este gravou
    let other = RunStore::new(&s.dir);
    assert_eq!(other.events().len(), 2);
    assert_eq!(other.get_str("01-a", "phase").as_deref(), Some("plan"));
    s.set("01-a", "phase", json!("exec"));
    s.event("notice", json!({"kind": "error", "text": "x", "task": ""}));
    assert_eq!(other.get_str("01-a", "phase").as_deref(), Some("exec"));
    assert_eq!(other.events().len(), 3);
    assert_eq!(orq::store::registered_runs(10).iter().filter(|r| r["run"] == json!(s.dir.to_string_lossy())).count(), 1);
}

#[test]
fn tempo_ativo_e_trava_do_motor() {
    common::isolate();
    let tmp = tempfile::tempdir().unwrap();
    common::git_init(tmp.path());
    let s = RunStore::new(&tmp.path().join("run"));
    s.create(tmp.path(), "1", false).unwrap();
    s.update_task("01-a", json!({"active_since": orq::store::now() - 10.0, "active_s": 5}));
    assert!(orq::store::active_seconds(&s.task_state("01-a"), None) >= 15.0);
    s.active_stop("01-a");
    let st = s.task_state("01-a");
    assert!(st.get("active_since").is_none() && st["active_s"].as_f64().unwrap() >= 15.0);
    assert!(!s.engine_alive());
    let lock = s.engine_lock(&[tmp.path().to_path_buf()]).unwrap();
    assert!(s.engine_alive());
    let other = RunStore::new(&tmp.path().join("run2"));
    other.create(tmp.path(), "1", false).unwrap();
    let err = other.engine_lock(&[tmp.path().to_path_buf()]).err().unwrap();
    assert!(err.to_string().contains("já há um motor"), "{err}"); // mesma worktree, outra execução
    drop(lock);
    assert!(!s.engine_alive());
    other.engine_lock(&[tmp.path().to_path_buf()]).unwrap();
}

#[test]
fn intervencao_padrao() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("orq.toml"), "").unwrap();
    let c = config::load(Some(tmp.path()), &Flags::default(), Some(&no_env())).unwrap();
    assert!(c.intervene());
    assert_eq!((c.intervene_seconds("decision_timeout"), c.intervene_seconds("reminder")), (3600, 7200));
    std::fs::write(tmp.path().join("orq.toml"), "[intervene]\nenabled = false\ndecision_timeout = \"5s\"\n").unwrap();
    let c = config::load(Some(tmp.path()), &Flags::default(), Some(&no_env())).unwrap();
    assert!(!c.intervene());
    assert_eq!(c.intervene_seconds("decision_timeout"), 5);
    assert_eq!(journal::result_text("ok_usuario"), Some("**ok (aceita pelo usuário)**"));
}

#[test]
fn linhas_da_intervencao() {
    let ask = json!({"type": "ask", "ts": "2026-09-26T10:00:00-03:00", "id": "q1", "task": "04-x", "kind": "blocked",
        "question": "E agora?", "diagnosis": "d", "options": [{"id": "1", "label": "Tentar"}], "recommended": "1"});
    let ans = json!({"type": "ask_answer", "ts": "2026-09-26T10:05:00-03:00", "id": "q1", "task": "04-x", "kind": "blocked",
        "question": "E agora?", "action": "retry", "note": "use Y", "answer": "1"});
    let rep = json!({"type": "ask_reply", "ts": "2026-09-26T10:03:00-03:00", "id": "q1", "task": "04-x", "text": "Falta X."});
    assert_eq!(journal::event_line(&ask).unwrap(), "[PRECISA DE VOCÊ] 04-x: E agora?");
    assert_eq!(journal::event_line(&ans).unwrap(), "[INTERVENÇÃO] 04-x: retry — use Y");
    assert_eq!(journal::event_line(&rep).unwrap(), "[OPERADOR] 04-x: Falta X.");
    let mut council = ans.clone();
    council["kind"] = json!("council");
    assert_eq!(journal::event_line(&council), None); // o evento decision já conta
    let md = journal::render(&[json!({"type": "run_start", "ts": ask["ts"]}), ask.clone(), ans.clone()]);
    assert!(md.contains("- **[INTERVENÇÃO]** [04-x](04-x/report.md) — E agora? → retry: use Y"));
    let task = journal::render_task(&[ask, rep, ans], "04-x");
    assert!(task.contains("### Pergunta ao usuário") && task.contains("**← recomendada**") && task.contains("**Resposta do usuário:** 1"));
    assert!(task.contains("esperando você") && task.contains("| esperando você | 5 min |"));
}

#[test]
fn etapas_e_retry_na_projecao_atual() {
    let ev = vec![
        json!({"type": "step", "ts": "2026-09-26T10:00:00-03:00", "task": "01-a", "call": "plan", "started": "2026-09-26T09:54:00-03:00", "duration_s": 360.0, "ok": true}),
        json!({"type": "notice", "ts": "2026-09-26T10:01:00-03:00", "task": "01-a", "kind": "retry", "archive": "01-a.tentativa-1", "text": "x"}),
        json!({"type": "step", "ts": "2026-09-26T10:10:00-03:00", "task": "01-a", "call": "exec-1-101000", "started": "2026-09-26T10:02:00-03:00", "duration_s": 61.5, "ok": false}),
        json!({"type": "review", "ts": "2026-09-26T10:12:00-03:00", "task": "01-a", "cycle": 1, "verdict": "approved"}),
        json!({"type": "step", "ts": "2026-09-26T10:12:00-03:00", "task": "01-a", "call": "review-1-101100", "started": "2026-09-26T10:11:00-03:00", "duration_s": 30, "waited_s": 120}),
    ];
    let st = journal::steps(&ev, "01-a");
    assert_eq!(st.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["exec c1", "revisão c1"]); // o plano é da tentativa arquivada
    assert_eq!((st[0].ok, st[1].ok), (Some(false), Some(true)));
    assert_eq!(journal::flow(&st), "exec c1 ✗ → revisão c1 ✓");
    assert_eq!(journal::steps_summary(&st), "exec 1 min · revisão 30 s");
    assert!(journal::steps_md(&st).contains(&"| revisão c1 ✓ | 30 s | 2 min |".to_string()));
    assert_eq!(journal::call_kind("plan-update-101500"), ("plan-update".to_string(), None));
    assert_eq!(journal::call_kind("vote-q1-2"), ("council".to_string(), None));
    assert!(journal::render(&ev).contains("Tentativas anteriores: [01-a](01-a.tentativa-1/report.md)"));
}

#[test]
fn stream_com_horario_e_historico_da_tarefa() {
    common::isolate();
    let tmp = tempfile::tempdir().unwrap();
    let s = RunStore::new(&tmp.path().join("run"));
    s.create(tmp.path(), "2", false).unwrap();
    s.stream("  [plan] › $ ls", "");
    s.stream("  [exec-1] texto", "01-a");
    s.log("exec-1: claude · m", "01-a");
    let stream = std::fs::read_to_string(&s.stream_path).unwrap();
    let lines: Vec<&str> = stream.lines().collect();
    let re = |p: &str| regex::Regex::new(p).unwrap();
    assert!(re(r"^── \d\d/\d\d/\d{4} ──$").is_match(lines[0])); // 1ª linha do processo: a data
    assert!(re(r"^\d\d:\d\d:\d\d   \[plan\] › \$ ls$").is_match(lines[1]) && lines.len() == 3);
    assert!(re(r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d   \[exec-1\] texto$").is_match(&std::fs::read_to_string(&s.log_path).unwrap()));
    let read_act = || std::fs::read_to_string(s.dir.join("01-a/activity.log")).unwrap();
    let act = read_act();
    let cols: Vec<Vec<&str>> = act.lines().map(|a| a.splitn(3, '\t').skip(1).collect()).collect();
    assert_eq!(cols, [["0", "  [exec-1] texto"], ["0", "exec-1: claude · m"]]);
    s.event("task_start", json!({"task": "01-a", "base": "abc", "task_file": "f"}));
    s.stream("  [exec-1] depois", "01-a");
    assert_eq!(read_act().lines().last().unwrap().split('\t').nth(1), Some("1"));
    assert!(act.starts_with("20") && act.split('\t').next().unwrap().contains('T'));
    assert!(!s.dir.join("plan").exists());
}

#[test]
fn progress_feito_atual_falta() {
    let tmp = tempfile::tempdir().unwrap();
    let mut fs: Vec<PathBuf> = Vec::new();
    for (n, body) in [("01-a", "# Seeder do cliente\n..."), ("02-b", "Comando novo"), ("03-c", "\n\n- Coordenadas")] {
        fs.push(tmp.path().join(format!("{n}.md")));
        std::fs::write(fs.last().unwrap(), body).unwrap();
    }
    let ev = vec![
        json!({"type": "exec", "task": "01-a", "summary": "Fez o seeder.", "commits": [{"hash": "abcdef1234", "message": "feat: x"}],
               "pending": ["o ng serve da 4201 serve bundle velho", "conferir no CI", "c", "d (quarta: fica de fora)"]}),
        json!({"type": "task_end", "task": "01-a", "result": "ok", "reason": "r"}),
        json!({"type": "note", "ts": "2026-09-26T11:00:00-03:00", "text": "use a lib X", "for_task": ""}),
        json!({"type": "note", "ts": "2026-09-26T11:01:00-03:00", "text": "só da 03", "for_task": "03-c"}),
    ];
    let p = context::progress(&ev, &fs, "02-b");
    assert!(p.contains("`02-b` (2 de 3)"));
    assert!(p.contains("- `01-a` — ok. Fez o seeder. Commits: `abcdef123` feat: x"));
    assert!(p.contains("  Pendências que ela deixou: o ng serve da 4201 serve bundle velho · conferir no CI · c\n"));
    assert!(!p.contains("quarta"));
    assert!(p.contains("- `03-c` — Coordenadas"));
    assert!(p.contains("(11:00) use a lib X") && !p.contains("só da 03"));
}

// --- notify --------------------------------------------------------------------------------------------------------
/// Servidor HTTP de uma resposta só. → (url, o que chegou)
fn one_shot(body: &'static str) -> (String, std::thread::JoinHandle<String>) {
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
        write!(sock, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        got
    });
    (url, handle)
}

fn ask() -> Value {
    json!({"id": "q1", "task": "04-x", "question": "Qual driver?", "recommended": "b",
           "options": [{"id": "a", "label": "A".repeat(80)}, {"id": "b", "label": "B"}, {"id": "c", "label": "C"}, {"id": "d", "label": "D"}]})
}

#[test]
fn publish_json() {
    let (server, got) = one_shot("{}");
    let cfg = notify::Ntfy { server, topic: "orq-abc".into() };
    let actions: Vec<Value> = (0..5).map(|i| json!({"a": i})).collect();
    assert!(notify::publish(&cfg, "t", "m", 5, &actions));
    let request = got.join().unwrap();
    let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert!(request.starts_with("POST / "));
    assert_eq!((body["topic"].as_str(), body["priority"].as_i64(), body["actions"].as_array().unwrap().len()), (Some("orq-abc"), Some(5), 3));
}

#[test]
fn publish_sem_rede_nao_quebra() {
    let cfg = notify::Ntfy { server: "http://127.0.0.1:1".into(), topic: "x".into() };
    assert!(!notify::publish(&cfg, "t", "m", 3, &[]));
    assert_eq!(notify::poll(&cfg, "123"), (vec![], "123".to_string()));
}

#[test]
fn ask_payload_botoes_e_limites() {
    let cfg = notify::Ntfy { server: "https://ntfy.sh".into(), topic: "orq-abc".into() };
    let p = notify::ask_payload(&cfg, "gt-v3", &ask());
    let labels: Vec<&str> = p.actions.iter().map(|a| a["label"].as_str().unwrap()).collect();
    assert!(labels.len() == 3 && labels[0].starts_with('2')); // recomendada primeiro (é a 2ª opção)
    assert_eq!((p.actions[0]["body"].as_str(), p.actions[0]["url"].as_str()), (Some("q1 2"), Some("https://ntfy.sh/orq-abc-r")));
    assert!(p.message.contains('★') && !p.message.contains("AAAA") && !p.message.contains("Qual driver")); // ntfy.sh é público
    assert_eq!((p.priority, p.title.as_str()), (5, "orq gt-v3 · 04-x precisa de você"));
}

#[test]
fn poll_le_as_respostas() {
    let (server, got) = one_shot("{\"id\":\"m1\",\"event\":\"open\"}\n{\"id\":\"m2\",\"event\":\"message\",\"message\":\"q1 2\"}\n");
    let cfg = notify::Ntfy { server, topic: "orq-abc".into() };
    assert_eq!(notify::poll(&cfg, "123"), (vec!["q1 2".to_string()], "m2".to_string()));
    assert!(got.join().unwrap().starts_with("GET /orq-abc-r/json?poll=1&since=123 "));
}

#[test]
fn setup_e_load() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("notify.toml");
    assert_eq!(notify::load(Some(&p)), None);
    // o tópico existente não é trocado, e o servidor configurado é o que recebe o teste
    let (server, got) = one_shot("{}");
    std::fs::write(&p, format!("server = \"{server}/\"\ntopic = \"orq-fixo\"\n")).unwrap();
    let cfg = notify::setup(Some(&p)).unwrap();
    assert_eq!(cfg, notify::Ntfy { server, topic: "orq-fixo".into() });
    assert!(got.join().unwrap().contains("orq-fixo"));
}
