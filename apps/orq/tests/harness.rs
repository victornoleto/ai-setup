mod common;

use std::cell::RefCell;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use common::*;
use orq::config::Role;
use orq::engine::block_on;
use orq::harness::{CallRequest, CallResult, Sink, classify, claude, codex, kiro, opencode};
use orq::wizard;
use serde_json::{Value, json};

fn fixture(name: &str) -> Vec<Value> {
    read(fixtures().join(name)).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn req(dir: &Path, harness: &str) -> CallRequest {
    CallRequest {
        role: Role { name: "executor".into(), harness: harness.into(), model: "m".into(), effort: "high".into(), account: "1".into(), count: 1, sandbox: "off".into() },
        name: "n".into(), prompt: "p".into(), schema: json!({"type": "object", "required": ["a"], "properties": {"a": {"type": "integer"}}}),
        cwd: dir.to_path_buf(), calls_dir: dir.to_path_buf(), read_only: false, session_id: None, resume: false, timeout: 10.0,
        env: Vec::new(), account_dir: None, thinking: false, sandbox: false, children_dir: None,
    }
}

/// Um CLI falso no PATH da chamada: engole o stdin, imprime o stream e sai com `rc`.
fn fake_cli(dir: &Path, name: &str, events: &[Value], rc: i32, mut req: CallRequest) -> CallRequest {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let stream = dir.join(format!("{name}-stream.jsonl"));
    std::fs::write(&stream, events.iter().map(|e| format!("{e}\n")).collect::<String>()).unwrap();
    let script = format!("#!/bin/sh\ncat >/dev/null\necho '[INFO] kas.server.starting' >&2\ncat '{}'\nexit {rc}\n", stream.display());
    std::fs::write(bin.join(name), script).unwrap();
    std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    req.env.push(("PATH".into(), format!("{}:{}", bin.display(), std::env::var("PATH").unwrap())));
    req
}

fn call(harness: &str, req: &CallRequest, sessions: &RefCell<Vec<String>>) -> CallResult {
    let sink = Sink { on_line: &|_| {}, on_session: &|sid| sessions.borrow_mut().push(sid.to_string()) };
    block_on(async {
        match harness {
            "claude" => claude::call(req, &sink).await,
            "codex" => codex::call(req, &sink).await,
            _ => kiro::call(req, &sink).await,
        }
    })
}

fn simple(harness: &str, req: &CallRequest) -> CallResult {
    call(harness, req, &RefCell::new(Vec::new()))
}

#[test]
fn codex_stream_e_resposta() {
    let evs = fixture("codex.jsonl");
    assert!(evs[0]["type"] == "thread.started" && evs[0]["thread_id"].is_string());
    let shown: Vec<String> = evs.iter().flat_map(|e| codex::render_event(e, false)).collect();
    assert!(shown.contains(&"› $ ls".to_string()), "{shown:?}");
    let last = evs.iter().filter(|e| e["item"]["type"] == "agent_message").next_back().unwrap()["item"]["text"].as_str().unwrap().to_string();
    assert_eq!(codex::parse_json(Some(&last)).unwrap(), json!({"option_id": "a", "rationale": "teste"}));
}

#[test]
fn opencode_stream_e_json() {
    let shown: Vec<String> = fixture("opencode.jsonl").iter().flat_map(|e| opencode::render_event(e, false)).collect();
    assert_eq!(shown, ["› $ ls"]);
    assert_eq!(opencode::extract_json("bla\n```json\n{\"a\": 1}\n```\nfim").unwrap(), json!({"a": 1}));
    assert_eq!(opencode::extract_json("texto {\"option_id\": \"b\", \"rationale\": \"x\"}").unwrap(), json!({"option_id": "b", "rationale": "x"}));
    assert!(opencode::extract_json("nada").is_none());
    let ev = json!({"type": "text", "part": {"text": "Pronto.\n```json\n{\n  \"a\": [\n  ],\n  \"b\": 1\n}\n```"}});
    assert_eq!(opencode::render_event(&ev, false), ["Pronto."]);
    let schema = json!({"type": "object", "required": ["a"], "properties": {"a": {"type": "integer"}}});
    assert!(opencode::is_valid(&json!({"a": 1}), &schema) && !opencode::is_valid(&json!({"a": "x"}), &schema));
}

#[test]
fn argv_por_acesso() {
    let t = tmp();
    let mut r = req(&t.path, "codex");
    r.read_only = true;
    let a = codex::argv(&r, "f");
    assert_eq!(a[a.len() - 5..a.len() - 3], ["-s", "read-only"]);
    (r.read_only, r.resume, r.session_id) = (false, true, Some("th1".into()));
    let a = codex::argv(&r, "f");
    assert!(a[..3] == ["codex", "exec", "resume"] && a[a.len() - 2..] == ["th1", "-"]);
    let a = opencode::argv(&r, "p");
    let s = a.iter().position(|x| x == "-s").unwrap();
    assert!(a.contains(&"--auto".to_string()) && a[s + 1] == "th1" && a[a.len() - 2..] == ["--", "p"]);
    (r.read_only, r.resume) = (true, false);
    assert!(claude::argv(&r).contains(&"--permission-mode".to_string()));
}

#[test]
fn classifica_o_erro_do_cli() {
    assert_eq!(classify("You've hit your usage limit, resets 3am"), Some("limit"));
    assert_eq!(classify("Error: 529 overloaded"), Some("transient"));
    assert_eq!(classify("Session ID x is already in use"), Some("session_exists"));
    assert_eq!(classify("syntax error"), None);
}

#[test]
fn claude_nega_subagent_em_background() {
    let t = tmp();
    let a = claude::argv(&req(&t.path, "claude"));
    let settings: Value = serde_json::from_str(&a[a.iter().position(|x| x == "--settings").unwrap() + 1]).unwrap();
    let hook = &settings["hooks"]["PreToolUse"][0];
    assert_eq!(hook["matcher"], "Agent|Task");
    assert!(hook["hooks"][0]["command"].as_str().unwrap().ends_with("_hook no-background-agent"));
    let run = |tool_input: Value| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_orq")).args(["_hook", "no-background-agent"]).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(json!({"tool_input": tool_input}).to_string().as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.code().unwrap(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    let (code, err) = run(json!({"prompt": "x", "run_in_background": true}));
    assert!(code == 2 && err.contains("primeiro plano"));
    assert_eq!(run(json!({"prompt": "x", "run_in_background": false})).0, 0);
    assert_eq!(run(json!({"prompt": "x"})).0, 0);
}

fn claude_result(t: &Tmp, result: Value, rc: i32) -> CallResult {
    let mut r = fake_cli(&t.path, "claude", &[result], rc, req(&t.path, "claude"));
    r.session_id = Some("s1".into());
    simple("claude", &r)
}

#[test]
fn claude_subagent_morto_no_fim_nao_vale_como_saida() {
    let t = tmp();
    let res = claude_result(&t, json!({"type": "result", "session_id": "s1", "is_error": false, "total_cost_usd": 1.5,
                                       "structured_output": {"status": "blocked"}, "subagent_stats": {"killed": {"system": 1}}}), 0);
    assert!(res.error.as_deref() == Some("background_killed") && res.output.is_none() && res.session_id.as_deref() == Some("s1") && res.cost == Some(1.5), "{res:?}");
}

#[test]
fn claude_saida_estruturada_e_custo() {
    let t = tmp();
    let res = claude_result(&t, json!({"type": "result", "session_id": "s1", "is_error": false, "total_cost_usd": 0.25, "structured_output": {"a": 1}}), 0);
    assert!(res.error.is_none() && res.output == Some(json!({"a": 1})) && res.cost == Some(0.25), "{res:?}");
    assert!(t.path.join("n.stream.jsonl").exists() && t.path.join("n.json").exists());
}

/// Tarefa que fala de rate limit ou de rede e falha: o erro é fatal, não espera de horas.
#[test]
fn claude_texto_do_modelo_nao_vira_limite_de_uso() {
    let t = tmp();
    let res = claude_result(&t, json!({"type": "result", "session_id": "s1", "is_error": false,
                                       "result": "Implementei o rate limit; o teste de network timed out resets at 3"}), 1);
    assert_eq!(res.error.as_deref(), Some("fatal"));
}

#[test]
fn claude_erro_do_cli_continua_classificado() {
    let t = tmp();
    let res = claude_result(&t, json!({"type": "result", "session_id": "s1", "is_error": true, "result": "Usage limit reached, resets 3am"}), 1);
    assert_eq!(res.error.as_deref(), Some("limit"));
}

#[test]
fn claude_render_system_em_texto() {
    let ev = json!({"type": "system", "subtype": "permission_denied", "session_id": "s1",
                    "message": "Dangerous rm operation detected: 'x'\n\nThis command changes directories before the removal"});
    let shown = claude::render_event(&ev, false);
    assert!(shown.len() == 1 && shown[0].starts_with("✗ permission_denied: Dangerous rm operation detected"), "{shown:?}");
    assert!(claude::render_event(&json!({"type": "system", "subtype": "init", "session_id": "s1"}), false).is_empty());
}

#[test]
fn evento_inesperado_nao_derruba_o_render() {
    assert_eq!(codex::render_event(&json!({"type": "turn.failed", "error": "texto"}), false), ["✗ texto"]);
    for ev in [json!({"type": "assistant", "message": "texto"}), json!({"type": "user", "message": {"content": "x"}}), json!([1]), json!({"type": "item.completed", "item": 3})] {
        claude::render_event(&ev, true);
        codex::render_event(&ev, true);
        opencode::render_event(&ev, true);
        kiro::Stream::default().render(&ev, true);
    }
}

#[test]
fn codex_turn_failed_com_error_em_texto() {
    let t = tmp();
    let r = fake_cli(&t.path, "codex", &[json!({"type": "turn.failed", "error": "falhou em texto"})], 1, req(&t.path, "codex"));
    let res = simple("codex", &r);
    assert!(res.error.as_deref() == Some("fatal") && res.message.contains("falhou em texto"), "{res:?}");
}

fn kiro_chunk(kind: &str, text: &str) -> Value {
    json!({"type": "sessionUpdate", "data": {"sessionId": "s", "update": {"sessionUpdate": kind, "content": {"type": "text", "text": text}}}})
}

#[test]
fn kiro_stream() {
    let mut view = kiro::Stream::default();
    let shown: Vec<String> = fixture("kiro.jsonl").iter().flat_map(|e| view.render(e, false)).collect();
    assert_eq!(shown, ["› $ ls", "› Read /repo/a.txt", "› Edit /repo/b.txt", "· 0,03 créditos"]);
    assert!(view.message == "{\"a\": \"conteudo-a\"}" && (view.credits - 0.03).abs() < 0.005);
    let mut v = kiro::Stream::default();
    let evs = [kiro_chunk("agent_thought_chunk", "pensa"), kiro_chunk("agent_message_chunk", "Pronto.\n```json\n{\"a\": 1}"),
               kiro_chunk("agent_message_chunk", "\n```"), json!({"type": "runFinished", "data": {}})];
    assert_eq!(evs.iter().flat_map(|e| v.render(e, true)).collect::<Vec<_>>(), ["(pensando) pensa", "Pronto."]);
}

#[test]
fn kiro_argv() {
    let t = tmp();
    let mut r = req(&t.path, "kiro");
    r.role.model = "claude-sonnet-5.5".into();
    r.read_only = true;
    let a = kiro::argv(&r);
    let after = |flag: &str| a[a.iter().position(|x| x == flag).unwrap() + 1].clone();
    assert_eq!(a[..5], ["kiro-cli", "chat", "--no-interactive", "--output-format", "stream-json"]);
    assert!(after("--model") == "claude-sonnet-5.5" && after("--effort") == "high");
    assert!(a.iter().any(|x| x.starts_with("--trust-tools=read_file")) && !a.contains(&"--trust-all-tools".to_string()));
    (r.read_only, r.resume, r.session_id) = (false, true, Some("sess_1".into()));
    let a = kiro::argv(&r);
    assert!(a.contains(&"--trust-all-tools".to_string()) && a[a.len() - 2..] == ["--resume-id", "sess_1"]);
}

#[test]
fn kiro_call_resposta_e_sessao() {
    let t = tmp();
    let end = json!({"type": "runFinished", "data": {"sessionId": "sess_x", "status": "success", "finalText": "Feito.\n```json\n{\"a\": 1}\n```", "finalTextTruncated": false}});
    let r = fake_cli(&t.path, "kiro-cli", &[json!({"type": "runStarted", "data": {}}), kiro_chunk("agent_message_chunk", "x"), end], 0, req(&t.path, "kiro"));
    let seen = RefCell::new(Vec::new());
    let res = call("kiro", &r, &seen);
    assert!(res.output == Some(json!({"a": 1})) && res.session_id.as_deref() == Some("sess_x") && res.error.is_none(), "{res:?}");
    assert_eq!(*seen.borrow(), ["s", "sess_x"]);
}

#[test]
fn kiro_call_erros() {
    let t = tmp();
    let msg = "The model 'x' is not available. (code -32000): {\"errorType\":\"InvalidModelError\",\"retryErrorType\":\"CLIENT_ERROR\"}";
    let r = fake_cli(&t.path, "kiro-cli", &[json!({"type": "runError", "data": {"sessionId": "s1", "message": msg}})], 1, req(&t.path, "kiro"));
    let res = simple("kiro", &r);
    assert!(res.error.as_deref() == Some("fatal") && res.message.contains("not available") && !res.message.contains("[INFO]"), "{res:?}");
    assert_eq!(kiro::error_kind("ThrottlingException: Too many requests"), "limit");
    assert_eq!(kiro::error_kind("Error: 529 overloaded"), "transient");
    let end = json!({"type": "runFinished", "data": {"sessionId": "s2", "finalText": "sem json", "finalTextTruncated": false}});
    let r = fake_cli(&t.path, "kiro-cli", &[end], 0, req(&t.path, "kiro"));
    let res = simple("kiro", &r);
    assert!(res.error.as_deref() == Some("no_output") && res.session_id.as_deref() == Some("s2"), "{res:?}");
}

// --- wizard ----------------------------------------------------------------------------------------------------------
fn repo_with_activity(tmp: &Path, ignore: bool) -> (std::path::PathBuf, std::path::PathBuf) {
    let repo = tmp.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    if ignore {
        std::fs::write(repo.join(".gitignore"), "/docs/.local/\n").unwrap();
    }
    git(&repo, &["add", "-A"]);
    commit_empty(&repo, "i");
    let act = repo.join("docs/.local/specs/mod/card");
    std::fs::create_dir_all(&act).unwrap();
    std::fs::write(act.join("notion.md"), "# Card\n").unwrap();
    (repo, act)
}

#[test]
fn scaffold_e_check() {
    let t = tmp();
    let (repo, act) = repo_with_activity(&t.path, true);
    let q = wizard::scaffold(&act, &repo).unwrap();
    assert!(q.join("orq.toml").exists() && read(q.join("regras.md")).contains(&format!("`{}`", repo.display())));
    let toml = |extra: &str| std::fs::write(q.join("orq.toml"), format!("{}[run]\nrules_file = \"regras.md\"\n{extra}", roles_fake())).unwrap();
    toml("");
    let r = wizard::inspect(&act);
    assert!(r.errors[0].contains("nenhuma tarefa (NN-nome.md) em"), "{:?}", r.errors);
    assert!(r.warnings.iter().any(|w| w.contains("marcadores")));
    std::fs::write(q.join("01-a.md"), "Faça A. Pronto quando: A existe.").unwrap();
    std::fs::write(q.join("02-b.md"), "x".repeat(7000)).unwrap();
    let r = wizard::inspect(&act);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.warnings.iter().any(|w| w.contains("02-b.md tem 7000")));
    assert!(r.warnings.iter().any(|w| w.starts_with("02-b.md não diz quando está pronta")));
    assert!(!r.warnings.iter().any(|w| w.starts_with("01-a.md não diz")));
    std::fs::write(q.join("regras.md"), "- Branch: `feat/x`. Confira.\n").unwrap();
    let r = wizard::inspect(&act);
    assert!(r.warnings.iter().any(|w| w.contains("pede a branch `feat/x`")) && !r.warnings.iter().any(|w| w.contains("marcadores")));
    assert!(!r.warnings.iter().any(|w| w.contains("não é ignorada")));
    assert!(r.info.iter().any(|l| l.starts_with("01-a — Faça A.")));
    assert!(r.warnings.iter().any(|w| w.starts_with("sem [verify] command")));
    std::fs::write(q.join("regras.md"), format!("- Branch: `{}`.\n", git(&repo, &["branch", "--show-current"]))).unwrap();
    assert!(!wizard::inspect(&act).warnings.iter().any(|w| w.contains("pede a branch")));
    assert_eq!(wizard::check(&act), 0);
    toml("[verify]\ncommand = \"make test\"\n");
    let r = wizard::inspect(&act);
    assert!(!r.warnings.iter().any(|w| w.contains("[verify]")));
    assert!(r.info.iter().any(|l| l.starts_with("verificação automática: `make test`")));
}

#[test]
fn fila_nao_ignorada_avisa() {
    let t = tmp();
    let (repo, act) = repo_with_activity(&t.path, false);
    let q = wizard::scaffold(&act, &repo).unwrap();
    std::fs::write(q.join("orq.toml"), roles_fake()).unwrap();
    std::fs::write(q.join("01-a.md"), "a").unwrap();
    assert!(wizard::inspect(&act).warnings.iter().any(|w| w.contains("não é ignorada")));
}

#[test]
fn new_abre_o_wizard() {
    let t = tmp();
    let (_, act) = repo_with_activity(&t.path, true);
    let q = act.join("orq");
    std::fs::create_dir_all(&q).unwrap();
    std::fs::write(q.join("orq.toml"), roles_fake()).unwrap(); // o harness fake só imprime o prompt
    let out = Command::new(env!("CARGO_BIN_EXE_orq")).args(["new", act.to_str().unwrap()]).env("XDG_STATE_HOME", t.path.join("state")).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("Use a skill orq-setup") && text.contains(&format!("Fila (destino): {}", q.display())) && text.contains("ainda não tem tarefas"), "{text}");
    assert!(q.join("regras.md").exists());
}
