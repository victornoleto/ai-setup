//! Compartilhado pelos testes: nenhum teste toca ~/.local/state/orq nem ~/.config/orq/notify.toml.
#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Once;

pub fn isolate() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let dir = tempfile::tempdir().unwrap().keep();
        orq::store::isolate(dir.join("state"));
        orq::notify::isolate(dir.join("sem-notify.toml"));
    });
}

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

pub fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(repo).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn git_init(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "t@t"]);
    git(dir, &["config", "user.name", "t"]);
}

// --- fila de teste com o harness fake ---------------------------------------------------------------------
use std::collections::HashMap;
use std::rc::Rc;

use orq::config::{self, Config, Flags};
use orq::engine::Engine;
use orq::store::RunStore;
use serde_json::{Value, json};

pub struct Tmp {
    _dir: tempfile::TempDir,
    pub path: PathBuf,
}

pub fn tmp() -> Tmp {
    isolate();
    let dir = tempfile::tempdir().unwrap();
    // caminho canônico: o motor compara repositórios pelo caminho resolvido
    let path = dir.path().canonicalize().unwrap();
    Tmp { _dir: dir, path }
}

pub const COMMIT_A: &str = "echo a >> a.txt && git add -A && git -c user.name=t -c user.email=t@t commit -qm a";

pub fn plan() -> Value {
    json!({"summary": "Criar a.txt.", "questions": []})
}

pub fn exec_ok() -> Value {
    json!({"_sh": COMMIT_A, "status": "done", "summary": "Feito.", "commits": [{"hash": "abc1234", "message": "a"}], "checks": [], "pending": []})
}

pub fn approved() -> Value {
    json!({"verdict": "approved", "summary": "ok", "highlights": [], "issues": [], "questions": []})
}

pub fn changes() -> Value {
    json!({"verdict": "changes", "summary": "não", "highlights": [],
           "issues": [{"severity": "alta", "where": "a.txt", "what": "x", "fix": "y"}], "questions": []})
}

pub fn question() -> Value {
    json!({"id": "nome", "question": "Nome?", "context": "c", "options": [
        {"id": "a", "label": "A", "detail": ""}, {"id": "b", "label": "B", "detail": ""}, {"id": "c", "label": "C", "detail": ""}]})
}

pub fn vote(option: &str) -> Value {
    json!({"option_id": option, "rationale": format!("r-{option}")})
}

/// Um objeto JSON com campos trocados ou acrescentados.
pub fn with(base: Value, over: Value) -> Value {
    let mut out = base;
    for (k, v) in over.as_object().unwrap() {
        out[k] = v.clone();
    }
    out
}

pub fn roles_fake() -> String {
    config::ROLES.iter().map(|r| format!("[roles.{r}]\nharness = \"fake\"\nmodel = \"script.json\"\n")).collect::<Vec<_>>().join("\n")
}

pub fn commit_empty(repo: &Path, msg: &str) {
    git(repo, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", msg]);
}

pub fn load(queue: &Path) -> Config {
    config::load(Some(queue), &Flags::default(), Some(&HashMap::new())).unwrap()
}

pub struct Queue<'a> {
    pub tasks: &'a [&'a str],
    pub extra_toml: &'a str,
    pub intervene: &'a str,
}

impl Default for Queue<'_> {
    fn default() -> Self {
        Queue { tasks: &["01-a"], extra_toml: "", intervene: "enabled = false" }
    }
}

pub fn make_queue_with(tmp: &Path, script: Value, opts: Queue) -> Config {
    let repo = tmp.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    commit_empty(&repo, "init");
    let q = tmp.join("fila");
    std::fs::create_dir_all(&q).unwrap();
    for t in opts.tasks {
        std::fs::write(q.join(format!("{t}.md")), format!("Tarefa {t}")).unwrap();
    }
    std::fs::write(q.join("script.json"), script.to_string()).unwrap();
    std::fs::write(q.join("orq.toml"), format!("{}\n[run]\nrepo = \"{}\"\n[intervene]\n{}\n{}", roles_fake(), repo.display(), opts.intervene, opts.extra_toml)).unwrap();
    load(&q)
}

pub fn make_queue(tmp: &Path, script: Value) -> Config {
    make_queue_with(tmp, script, Queue::default())
}

pub fn set_script(cfg: &Config, script: Value) {
    std::fs::write(cfg.queue_dir.join("script.json"), script.to_string()).unwrap();
}

pub fn engine(tmp: &Path, cfg: &Config) -> Rc<Engine> {
    let s = Rc::new(RunStore::new(&tmp.join("run")));
    s.create(&cfg.queue_dir, "2", true).unwrap();
    let e = fast(Engine::new(cfg.clone(), s).unwrap());
    e.start_event();
    e
}

/// Outro motor sobre o mesmo run dir (o `orq resume`).
pub fn reopen(e: &Engine, cfg: &Config) -> Rc<Engine> {
    fast(Engine::new(cfg.clone(), Rc::new(RunStore::new(&e.s.dir))).unwrap())
}

fn fast(e: Rc<Engine>) -> Rc<Engine> {
    e.poll_interval.set(0.02);
    e.retry_delay.set(0.0);
    e
}

pub fn run(e: &Engine) -> bool {
    orq::engine::block_on(e.run()).unwrap()
}

/// Roda o motor até `until` valer e o interrompe ali (o Ctrl+C no meio de uma chamada).
pub fn run_until(e: &Engine, until: impl Fn() -> bool) {
    orq::engine::block_on(async {
        let watch = async {
            for _ in 0..500 {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                if until() {
                    return;
                }
            }
            panic!("a condição não chegou em 10 s");
        };
        tokio::select! {
            done = e.run() => panic!("o motor terminou antes da condição: {done:?}"),
            _ = watch => {}
        }
    });
}

/// Roda `e.run()` com outra tarefa ao lado (o usuário no painel). → o resultado do motor.
pub fn run_with(e: &Engine, side: impl Future<Output = ()>) -> bool {
    orq::engine::block_on(async { tokio::join!(e.run(), side).0 }).unwrap()
}

pub async fn wait_for(what: &str, cond: impl Fn() -> bool) {
    for _ in 0..1000 {
        if cond() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("não aconteceu em 10 s: {what}");
}

pub fn types(e: &Engine) -> Vec<String> {
    e.s.events().iter().map(|x| x["type"].as_str().unwrap_or("").to_string()).collect()
}

pub fn of(e: &Engine, kind: &str) -> Vec<Value> {
    e.s.events().iter().filter(|x| x["type"] == kind).cloned().collect()
}

pub fn notices(e: &Engine, kind: &str) -> Vec<Value> {
    e.s.events().iter().filter(|x| x["type"] == "notice" && x["kind"] == kind).cloned().collect()
}

pub fn result(e: &Engine, task: &str) -> String {
    e.s.get_str(task, "result").unwrap_or_default()
}

pub fn read(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path.as_ref()).unwrap_or_else(|err| panic!("{}: {err}", path.as_ref().display()))
}

/// O primeiro arquivo de `dir` cujo nome começa com `prefix` e termina com `suffix`.
pub fn find(dir: impl AsRef<Path>, prefix: &str, suffix: &str) -> PathBuf {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir.as_ref())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix) && n.ends_with(suffix)))
        .collect();
    found.sort();
    found.into_iter().next().unwrap_or_else(|| panic!("nenhum {prefix}*{suffix} em {}", dir.as_ref().display()))
}

pub fn exists(dir: impl AsRef<Path>, prefix: &str, suffix: &str) -> bool {
    std::fs::read_dir(dir.as_ref()).into_iter().flatten().flatten().any(|e| e.file_name().to_str().is_some_and(|n| n.starts_with(prefix) && n.ends_with(suffix)))
}
