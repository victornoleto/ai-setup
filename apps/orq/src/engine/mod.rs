//! O laço de uma tarefa: plano → (conselho) → execução → revisão → correção … → takeover → revisão final.
//! Com `[plan] ahead`, antes da primeira execução o planejador rascunha o plano de todas as tarefas, em ordem, o
//! dono aprova (com prazo) e cada tarefa revalida o próprio rascunho quando começa.
//! Cada fase é gravada em state.json antes de rodar; `orq resume` recomeça da fase em curso, retomando as sessões.
//! As tentativas, a espera no limite de uso e a troca de conta valem para todo harness.
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::{Rc, Weak};
use std::sync::LazyLock;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use chrono::{Local, NaiveDateTime, TimeDelta, Timelike};
use regex::Regex;
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::assets;
use crate::config::Config;
use crate::harness::{Beat, CallRequest, Harness, Sink, shorten_paths};
use crate::journal::call_base;
use crate::notify::{self, Ntfy};
use crate::store::{RunStore, now, now_iso, queue_label};
use crate::val::{g, truthy};

mod queue;
mod task;

pub use task::{Phase, Task};

pub const OK_RESULTS: [&str; 4] = crate::journal::OK_RESULTS;
/// Papéis que nunca escrevem no repositório.
const READ_ONLY_ROLES: [&str; 4] = ["voter", "tiebreak", "operator", "narrator"];

/// A tarefa não consegue seguir sozinha. Com `[intervene]`, vira pergunta ao usuário; sem, encerra a tarefa.
#[derive(Debug, Clone)]
pub struct Problem {
    /// failed | blocked
    pub result: String,
    pub reason: String,
    /// A fase que um "tentar de novo" refaz.
    pub phase: Phase,
}

/// Por que uma fase não devolveu a seguinte.
#[derive(Debug)]
pub enum Flow {
    /// `/stop`: a execução para no ponto seguro; `orq resume` continua dali.
    Stop,
    /// A tarefa terminou (resultado já gravado); o laço volta para a fila.
    Ended,
    Problem(Problem),
    /// Erro do próprio motor (disco, configuração): derruba a execução.
    Fatal(anyhow::Error),
}

impl From<anyhow::Error> for Flow {
    fn from(err: anyhow::Error) -> Flow {
        Flow::Fatal(err)
    }
}

impl From<std::io::Error> for Flow {
    fn from(err: std::io::Error) -> Flow {
        Flow::Fatal(err.into())
    }
}

pub type R<T> = std::result::Result<T, Flow>;

pub fn problem<T>(result: &str, reason: impl Into<String>, phase: Phase) -> R<T> {
    Err(Flow::Problem(Problem { result: result.into(), reason: reason.into(), phase }))
}

pub fn prompt(name: &str, kv: &[(&str, String)]) -> Result<String> {
    assets::prompt(name, kv)
}

const PUSH_URL_PREFIXES: [&str; 11] =
    ["https://", "http://", "ssh://", "git://", "git+ssh://", "file://", "git@", "/", "./", "../", "~"];

/// `git push` bloqueado nos processos filhos, por GIT_CONFIG_*: pushurl inválido para cada remote e, para
/// `git push <url>`, toda URL de push reescrita (pushInsteadOf) para um protocolo que não existe. O fetch não muda.
/// É trava contra o reflexo do agente, não contra quem limpa o ambiente de propósito: isso é do sandbox.
pub fn block_push_env(repos: &[PathBuf]) -> Result<Vec<(String, String)>> {
    let mut remotes: Vec<String> = Vec::new();
    for repo in repos {
        let out = Command::new("git").arg("-C").arg(repo).arg("remote").output()?;
        if !out.status.success() {
            return Err(anyhow!("{} não é um repositório git", repo.display()));
        }
        remotes.extend(String::from_utf8_lossy(&out.stdout).split_whitespace().map(str::to_string));
    }
    remotes.sort();
    remotes.dedup();
    let mut i: usize = std::env::var("GIT_CONFIG_COUNT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut env = Vec::new();
    let mut add = |key: String, value: &str| {
        env.push((format!("GIT_CONFIG_KEY_{i}"), key));
        env.push((format!("GIT_CONFIG_VALUE_{i}"), value.to_string()));
        i += 1;
    };
    for remote in &remotes {
        add(format!("remote.{remote}.pushurl"), "blocked://orq-sem-push");
    }
    for prefix in PUSH_URL_PREFIXES {
        add("url.blocked://orq-sem-push/.pushInsteadOf".into(), prefix);
    }
    env.push(("GIT_CONFIG_COUNT".into(), i.to_string()));
    Ok(env)
}

/// Quem só lê roda ao lado do executor: um `git status` ou `git diff` dele não pode segurar o index.lock e derrubar
/// um commit. O `git diff` ignora o GIT_OPTIONAL_LOCKS (git 2.43): vai mais uma entrada no GIT_CONFIG_* do bloqueio de push.
fn no_index_lock(env: &mut Vec<(String, String)>) {
    if let Some((_, count)) = env.iter_mut().find(|(k, _)| k == "GIT_CONFIG_COUNT") {
        let i: usize = count.parse().unwrap_or(0);
        *count = (i + 1).to_string();
        env.extend([(format!("GIT_CONFIG_KEY_{i}"), "diff.autoRefreshIndex".into()), (format!("GIT_CONFIG_VALUE_{i}"), "false".into())]);
    }
    env.push(("GIT_OPTIONAL_LOCKS".into(), "0".into()));
}

static RESET_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)resets? (?:at )?(\d{1,2})(?::(\d{2}))? ?(am|pm)?").unwrap());

/// Segundos até o reset citado na mensagem ('resets 3am', 'resets at 3:30 PM'); sem horário, `poll_s`.
pub fn reset_wait(text: &str, poll_s: u64, at: Option<NaiveDateTime>) -> u64 {
    let Some(m) = RESET_RE.captures(text) else { return poll_s };
    let mut hour: u32 = m[1].parse().unwrap_or(99);
    let minute: u32 = m.get(2).map_or(0, |x| x.as_str().parse().unwrap_or(99));
    match m.get(3).map(|x| x.as_str().to_lowercase()).as_deref() {
        Some("pm") if hour < 12 => hour += 12,
        Some("am") if hour == 12 => hour = 0,
        _ => {}
    }
    let at = at.unwrap_or_else(|| Local::now().naive_local());
    let Some(mut target) = at.with_hour(hour).and_then(|t| t.with_minute(minute)).and_then(|t| t.with_second(0)).and_then(|t| t.with_nanosecond(0))
    else {
        return poll_s;
    };
    if target <= at {
        target += TimeDelta::days(1);
    }
    (target - at).num_seconds().max(0) as u64 + 120
}

/// Saída de `git -C repo …`, ou vazio se falhar.
pub fn git(repo: &Path, args: &[&str]) -> String {
    match Command::new("git").arg("-C").arg(repo).args(args).output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => String::new(),
    }
}

pub fn hms() -> String {
    Local::now().format("%H%M%S").to_string()
}

pub fn new_uuid() -> String {
    let mut b = [0u8; 16];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        b = (nanos ^ (std::process::id() as u128) << 64).to_le_bytes();
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

#[derive(Debug, Clone, Default)]
pub struct CallOpts {
    /// Sessão a retomar, ou None para uma nova.
    pub sid: Option<String>,
    pub resume: bool,
    /// False: responde mesmo com a execução pausada (operador, narrador).
    pub ungated: bool,
    pub read_only: bool,
}

impl CallOpts {
    pub fn resume(sid: Option<String>) -> CallOpts {
        CallOpts { sid, resume: true, ..Default::default() }
    }

    pub fn background() -> CallOpts {
        CallOpts { ungated: true, ..Default::default() }
    }
}

type CallHook = Box<dyn Fn(&Engine, &str, &str, &str)>;
type TaskHook = Box<dyn Fn(&Engine, &str)>;

pub struct Engine {
    pub cfg: Config,
    pub s: Rc<RunStore>,
    pub rules: RefCell<String>,
    harnesses: RefCell<HashMap<String, Rc<Harness>>>,
    git_env: RefCell<Vec<(String, String)>>,
    stream_mode: String,
    thinking: bool,
    /// Tarefas por que o laço já passou nesta execução.
    pub handled: RefCell<HashSet<String>>,
    /// `--next N`: tarefas que esta subida do motor ainda executa; None = todas.
    pub budget: Cell<Option<usize>>,
    /// Tarefas executadas nesta subida.
    pub(crate) ran: Cell<usize>,
    /// /plan em curso, por tarefa: a revalidação espera.
    pub(crate) redrafts: RefCell<HashMap<String, JoinHandle<()>>>,
    /// Narrações em curso, por tarefa.
    pub(crate) narrations: RefCell<HashMap<String, JoinHandle<()>>>,
    /// Mensagens do narrador (id) que esperam a chamada em curso, por tarefa.
    pub(crate) narrate_queue: RefCell<HashMap<String, Vec<String>>>,
    /// As mensagens desta subida do motor, por id, como foram gravadas por último.
    pub(crate) messages: RefCell<HashMap<String, Value>>,
    /// A mensagem da fase em curso, por tarefa.
    pub(crate) open_messages: RefCell<HashMap<String, String>>,
    /// None: sem ~/.config/orq/notify.toml, só o notify-send.
    pub notifier: RefCell<Option<Ntfy>>,
    /// Erro transitório: espera antes de tentar de novo (segundos).
    pub retry_delay: Cell<f64>,
    /// <run>/children: marcadores dos grupos de processos vivos.
    pub children_dir: RefCell<Option<PathBuf>>,
    // --- controle (control.rs) ---
    pub paused: Cell<bool>,
    pub stop: Cell<bool>,
    pub resumed: Notify,
    pub background: RefCell<Vec<tokio::task::AbortHandle>>,
    pub(crate) running_ops: RefCell<HashSet<String>>,
    pub poll_interval: Cell<f64>,
    // --- ganchos de teste ---
    /// Antes de cada chamada a um papel: (tarefa, papel, nome da chamada).
    pub before_call: RefCell<Option<CallHook>>,
    /// Depois de cada tarefa da fila.
    pub after_task: RefCell<Option<TaskHook>>,
    me: Weak<Engine>,
}

impl Engine {
    pub fn new(cfg: Config, store: Rc<RunStore>) -> Result<Rc<Engine>> {
        let rules = cfg.rules_text()?;
        let control = store.top("control").unwrap_or_else(|| json!({}));
        let stream_mode = cfg.get(&["ui", "stream"]).and_then(Value::as_str).unwrap_or("main").to_string();
        let thinking = cfg.flag(&["ui", "thinking"], false);
        Ok(Rc::new_cyclic(|me| Engine {
            cfg,
            rules: RefCell::new(rules),
            harnesses: RefCell::new(HashMap::new()),
            git_env: RefCell::new(Vec::new()),
            stream_mode,
            thinking,
            handled: RefCell::new(HashSet::new()),
            budget: Cell::new(None),
            ran: Cell::new(0),
            redrafts: RefCell::new(HashMap::new()),
            narrations: RefCell::new(HashMap::new()),
            narrate_queue: RefCell::new(HashMap::new()),
            messages: RefCell::new(HashMap::new()),
            open_messages: RefCell::new(HashMap::new()),
            notifier: RefCell::new(notify::load(None)),
            retry_delay: Cell::new(120.0),
            children_dir: RefCell::new(None),
            paused: Cell::new(truthy(g(&control, "paused"))),
            stop: Cell::new(truthy(g(&control, "stop"))),
            resumed: Notify::new(),
            background: RefCell::new(Vec::new()),
            running_ops: RefCell::new(HashSet::new()),
            poll_interval: Cell::new(1.0),
            before_call: RefCell::new(None),
            after_task: RefCell::new(None),
            me: me.clone(),
            s: store,
        }))
    }

    pub(crate) fn rc(&self) -> Rc<Engine> {
        self.me.upgrade().expect("o motor vive enquanto roda")
    }

    // --- infraestrutura -----------------------------------------------------------------------------
    pub fn harness(&self, name: &str) -> Result<Rc<Harness>> {
        if let Some(h) = self.harnesses.borrow().get(name) {
            return Ok(h.clone());
        }
        let h = Rc::new(Harness::make(name, &self.cfg.queue_dir)?);
        self.harnesses.borrow_mut().insert(name.to_string(), h.clone());
        Ok(h)
    }

    /// Testes: as chamadas feitas ao harness fake, em ordem.
    pub fn fake_calls(&self) -> Vec<CallRequest> {
        match self.harness("fake").as_deref() {
            Ok(Harness::Fake(fake)) => fake.calls.borrow().clone(),
            _ => Vec::new(),
        }
    }

    pub fn task_files(&self) -> Vec<PathBuf> {
        crate::config::task_files(&self.cfg.queue_dir)
    }

    pub(crate) fn task_cfg<'a>(&'a self, t: Option<&'a Task>) -> &'a Config {
        t.map_or(&self.cfg, |t| &t.cfg)
    }

    pub(crate) fn task_env(&self, t: Option<&Task>) -> Vec<(String, String)> {
        let mut env = self.git_env.borrow().clone();
        env.extend([
            ("ORQ_TASK_ID".to_string(), t.map_or(String::new(), |t| t.id.clone())),
            ("ORQ_TASK_REPO".to_string(), self.task_cfg(t).repo().to_string_lossy().into_owned()),
            ("ORQ_QUEUE_DIR".to_string(), self.cfg.queue_dir.to_string_lossy().into_owned()),
            ("ORQ_RUN_DIR".to_string(), self.s.dir.to_string_lossy().into_owned()),
        ]);
        env
    }

    /// Sessão retomada: acrescenta o que o usuário mandou desde o último prompt dela. Sessão nova já recebe
    /// tudo pelo PROGRESS.
    fn with_inbox(&self, t: Option<&Task>, sid: Option<&str>, resume: bool, text: &str) -> String {
        let (Some(t), Some(sid), true) = (t, sid, resume) else { return text.to_string() };
        // nº de eventos quando a sessão recebeu o último prompt
        let seen = self.s.top_map("sessions").get(sid).and_then(Value::as_u64).unwrap_or(0) as usize;
        let events = self.s.events();
        let msgs = crate::context::user_messages(events.iter().skip(seen), &t.id);
        if msgs.is_empty() { text.to_string() } else { format!("{text}{}", crate::context::inbox_block(&msgs)) }
    }

    fn mark_session(&self, sid: Option<&str>, seen: usize) {
        if let Some(sid) = sid {
            let mut sessions = self.s.top_map("sessions");
            sessions.insert(sid.to_string(), json!(seen));
            self.s.set_top("sessions", Value::Object(sessions));
        }
    }

    /// Ponto seguro entre duas chamadas: pausa e parada pedidas pelo painel valem aqui.
    pub async fn checkpoint(&self) -> R<()> {
        self.control_checkpoint().await?;
        self.s.healthy().map_err(Flow::Fatal)
    }

    fn silent(&self, role: &str) -> bool {
        self.stream_mode == "none" || (self.stream_mode == "main" && matches!(role, "voter" | "tiebreak" | "narrator"))
    }

    /// Uma chamada a um papel, com as tentativas. → (saída estruturada ou None, id da sessão)
    pub async fn call(
        &self, t: Option<&Task>, role_name: &str, name: &str, schema_name: &str, prompt_text: &str, opts: CallOpts,
    ) -> R<(Option<Value>, Option<String>)> {
        let role = self.cfg.roles.get(role_name).cloned().ok_or_else(|| anyhow!("papel desconhecido: {role_name}"))?;
        let h = self.harness(&role.harness)?;
        let is_claude = role.harness == "claude";
        let mut account = role.account.clone();
        let calls_dir = t.map_or_else(|| self.s.dir.join(role_name), |t| t.dir.clone()).join("calls");
        std::fs::create_dir_all(&calls_dir)?;
        std::fs::write(calls_dir.join(format!("{name}.prompt.md")), prompt_text)?;
        let tid = t.map_or("", |t| t.id.as_str());
        let key = format!("{tid}:{role_name}:{}", call_base(name));
        let (mut sid, mut resume) = (opts.sid.clone(), opts.resume);
        // o resumo é sempre sessão nova: a de uma narração abortada não se retoma
        let resumable = role_name != "narrator";
        if let Some(active) = self.s.top_map("active_calls").get(&key).filter(|_| resumable) {
            sid = g(active, "sid").as_str().map(str::to_string);
            resume = truthy(g(active, "resume"));
            if let Some(saved) = g(active, "account").as_str() {
                account = saved.to_string();
            }
        }
        if !resume && sid.is_none() && h.preset_session_ids() {
            sid = Some(new_uuid());
        }
        let save_session = |new_sid: Option<&str>, can_resume: bool, account: &str| {
            if !resumable {
                return;
            }
            let record = json!({"sid": new_sid, "resume": can_resume, "account": account});
            let mut calls = self.s.top_map("active_calls");
            if calls.get(&key) != Some(&record) {
                calls.insert(key.clone(), record);
                self.s.set_top("active_calls", Value::Object(calls));
            }
        };
        save_session(sid.as_deref(), resume, &account);
        let (t0, started_iso) = (now(), now_iso());
        let (mut retried, mut waited, mut cost_sum) = (0.0f64, 0u64, 0.0f64);
        let (mut tries, mut transient_tries, mut asked_again) = (0u32, 0u32, false);
        let limit_s = self.cfg.seconds("limit_max_wait");
        let mut prompt_text = prompt_text.to_string();
        let schema = assets::schema(schema_name)?;
        let finish = |output: Option<Value>, result_sid: Option<String>, tries: u32, waited: f64, cost_sum: f64| {
            let mut calls = self.s.top_map("active_calls");
            calls.remove(&key);
            self.s.set_top("active_calls", Value::Object(calls));
            // o conselho grava uma etapa só (council::decide); o narrador não é etapa da tarefa
            if !tid.is_empty() && !matches!(role_name, "voter" | "tiebreak" | "narrator") {
                self.s.event("step", json!({
                    "task": tid, "role": role_name, "call": name, "started": started_iso,
                    "duration_s": ((now() - t0) * 10.0).round() / 10.0, "waited_s": waited, "tries": tries,
                    "cost": (cost_sum * 10000.0).round() / 10000.0, "ok": output.is_some()}));
            }
            Ok((output, result_sid))
        };
        loop {
            if !opts.ungated {
                self.checkpoint().await?; // o operador (ungated) responde mesmo com a execução pausada
            }
            tries += 1;
            if let Some(hook) = self.before_call.borrow().as_ref() {
                hook(self, tid, role_name, name);
            }
            let seen = self.s.events().len();
            let full_prompt = self.with_inbox(t, sid.as_deref(), resume, &prompt_text);
            let acc = if is_claude { format!(" · conta {account}") } else { String::new() };
            self.s.log(
                &format!("{name}: {}{acc} · {} · effort {} · {} {}", role.harness, role.model, role.effort,
                         if resume { "resume" } else { "new" }, crate::val::head(sid.as_deref().unwrap_or("-"), 8)),
                tid,
            );
            let repo = self.task_cfg(t).repo();
            let mut env = self.task_env(t);
            if READ_ONLY_ROLES.contains(&role_name) {
                no_index_lock(&mut env);
            }
            let req = CallRequest {
                role: role.clone(), name: name.to_string(), prompt: full_prompt, schema: schema.clone(), cwd: repo.clone(),
                calls_dir: calls_dir.clone(), read_only: opts.read_only || READ_ONLY_ROLES.contains(&role_name),
                session_id: sid.clone(), resume, timeout: self.cfg.seconds("call_timeout") as f64, env,
                account_dir: if is_claude { self.cfg.claude_config_env(&account)? } else { None },
                thinking: self.thinking, sandbox: role.sandbox == "home", children_dir: self.children_dir.borrow().clone(),
            };
            let silent = self.silent(role_name);
            let on_line = |line: &str| {
                if !silent {
                    self.s.stream(&format!("  [{name}] {}", shorten_paths(line, &self.cfg.repo(), &self.s.dir)), tid);
                }
            };
            // o conselho e o narrador rodam ao lado do trabalho da tarefa: não são a atividade dela
            let live = !tid.is_empty() && !matches!(role_name, "voter" | "tiebreak" | "narrator");
            if live {
                self.s.append_jsonl(tid, "live.jsonl", json!({"kind": "call", "call": name, "model": role.model}));
            }
            let on_beat = |beat: Beat| {
                if live {
                    let beat = match beat {
                        Beat::Act { tool, target, note, id } => Beat::Act { tool, target: shorten_paths(&target, &repo, &self.s.dir), note, id },
                        other => other,
                    };
                    self.s.append_jsonl(tid, "live.jsonl", beat.json());
                }
            };
            let on_session = |new_sid: &str| save_session(Some(new_sid), true, &account);
            let res = {
                // o narrador roda ao lado da chamada da tarefa: o tempo ativo é dela, não dele
                let _active = ActiveGuard::start(&self.s, if role_name == "narrator" { "" } else { tid });
                h.call(&req, &Sink { on_line: &on_line, on_beat: &on_beat, on_session: &on_session }).await
            };
            self.s.add_cost(res.cost, tid, role_name);
            cost_sum += res.cost.unwrap_or(0.0);
            if let Some(new_sid) = &res.session_id {
                save_session(Some(new_sid), true, &account);
            }
            let result_sid = res.session_id.clone().or_else(|| sid.clone());
            self.mark_session(result_sid.as_deref(), seen);
            let total_wait = waited as f64 + retried;
            let Some(error) = res.error.as_deref() else {
                return finish(res.output, result_sid, tries, total_wait, cost_sum);
            };
            if role_name == "narrator" {
                // resumo é acessório: uma tentativa, sem espera de limite nem aviso no journal
                self.s.log(&format!("{name} falhou ({error}): {}", crate::val::head(&res.message, 200)), tid);
                return finish(None, result_sid, tries, total_wait, cost_sum);
            }
            let adopt_session = |resume: &mut bool, sid: &mut Option<String>| {
                if !*resume && res.session_id.is_some() {
                    *resume = true;
                    *sid = res.session_id.clone();
                }
            };
            match error {
                "timeout" => {
                    let limit = self.cfg.get(&["time", "call_timeout"]).map(crate::val::py).unwrap_or_default();
                    self.s.notice("timeout", &format!("{name} passou de {limit} e foi encerrada."), tid);
                    return finish(None, result_sid, tries, total_wait, cost_sum);
                }
                "session_exists" if !resume => {
                    resume = true; // retomada depois de uma queda: a sessão "nova" já existe
                }
                "limit" => {
                    let fallback = self.cfg.fallback_account();
                    if is_claude && !fallback.is_empty() && fallback != account {
                        self.s.notice("account_switch", &format!("Limite de uso na conta {account} em {name}; trocando para a conta {fallback}."), tid);
                        account = fallback; // resume funciona entre contas: projects/ é compartilhado
                        continue;
                    }
                    let wait_s = reset_wait(&res.message, self.cfg.seconds("limit_poll"), None);
                    if waited + wait_s > limit_s {
                        let max = self.cfg.get(&["time", "limit_max_wait"]).map(crate::val::py).unwrap_or_default();
                        self.s.notice("limit_giveup", &format!("Limite de uso em {name}; a espera passaria de {max}. Chamada abandonada."), tid);
                        return finish(None, result_sid, tries, total_wait, cost_sum);
                    }
                    self.s.notice("limit_wait", &format!("Limite de uso em {name} ({}); esperando {} min.", role.harness, wait_s / 60), tid);
                    if wait_s >= 1800 {
                        self.notify(&format!("orq {} · limite de uso", self.queue_name()), &format!("{name}: esperando {} min.", wait_s / 60), 3, &[]);
                    }
                    self.wait_retry(wait_s as f64, opts.ungated).await?;
                    waited += wait_s;
                    adopt_session(&mut resume, &mut sid);
                }
                // contador próprio: esperar o limite de uso ou achar a sessão já criada não gasta estas tentativas
                "transient" if transient_tries < 4 => {
                    transient_tries += 1;
                    let delay = self.retry_delay.get();
                    self.s.log(&format!("{name}: erro transitório (tentativa {transient_tries}), nova tentativa em {delay} s"), tid);
                    self.wait_retry(delay, opts.ungated).await?;
                    retried += delay;
                    adopt_session(&mut resume, &mut sid);
                }
                "no_output" if !asked_again && res.session_id.is_some() => {
                    self.s.log(&format!("{name}: resposta sem saída estruturada; retomando a sessão uma vez"), tid);
                    (asked_again, resume, sid) = (true, true, res.session_id.clone());
                    prompt_text = "Responda de novo, preenchendo a saída estruturada do schema pedido.\n".into();
                }
                "background_killed" if !asked_again && result_sid.is_some() => {
                    self.s.notice("background_killed", &format!("{name}: {}; retomando a sessão uma vez", res.message), tid);
                    (asked_again, resume, sid) = (true, true, result_sid.clone());
                    prompt_text = "A sessão anterior terminou com um subagent em background, que foi encerrado sem terminar: o \
                                   resultado dele se perdeu. Confira `git status` e `git log`, termine você mesmo, em primeiro \
                                   plano, e só então devolva a saída estruturada.\n"
                        .into();
                }
                _ => {
                    self.s.notice("error", &format!("{name} falhou ({error}): {}", res.message), tid);
                    return finish(None, result_sid, tries, total_wait, cost_sum);
                }
            }
        }
    }

    async fn wait_retry(&self, seconds: f64, ungated: bool) -> R<()> {
        let end = now() + seconds;
        while now() < end {
            if !ungated {
                self.checkpoint().await?;
            } else if self.stop.get() {
                return Err(Flow::Stop);
            }
            let step = self.poll_interval.get().min((end - now()).max(0.0));
            tokio::time::sleep(Duration::from_secs_f64(step)).await;
        }
        Ok(())
    }

    // --- fila ---------------------------------------------------------------------------------------
    pub fn queue_name(&self) -> String {
        queue_label(&self.cfg.queue_dir)
    }

    /// notify-send no desktop e, com notify.toml, ntfy no celular. Falha de rede só vai para o log.
    pub fn notify(&self, title: &str, message: &str, priority: i64, actions: &[Value]) {
        notify::desktop(&format!("{title}: {message}"));
        // ntfy.sh é público: o título (só fila, tarefa e palavras fixas) sai; a mensagem, texto livre, fica no desktop
        let external = "Consulte o painel para ver o resultado e os detalhes da execução.";
        if let Some(cfg) = self.notifier.borrow().as_ref() {
            if !notify::publish(cfg, title, external, priority, actions) {
                self.s.log("aviso: o ntfy não respondeu (a execução segue)", "");
            }
        }
    }

    pub fn start_event(&self) {
        self.s.set_top("config", self.cfg.raw.clone());
        let label = |role: &str| self.cfg.roles.get(role).map(|r| r.label()).unwrap_or_default();
        self.s.event("run_start", json!({
            "queue": self.queue_name(), "repo": self.cfg.repo().to_string_lossy(),
            "account": self.cfg.get(&["accounts", "claude", "default"]).map(crate::val::py).unwrap_or_default(),
            "planner": label("planner"), "executor": label("executor"), "voter": label("voter"),
            "tiebreak": label("tiebreak"), "voters": self.cfg.voters(), "max_cycles": self.cfg.max_cycles()}));
    }

    /// Roda a fila até o fim, até um `/stop` ou até um erro do motor. → todas as tarefas terminaram bem?
    pub async fn run(&self) -> Result<bool> {
        *self.git_env.borrow_mut() = block_push_env(&self.cfg.repos())?;
        if self.task_files().is_empty() {
            return Err(anyhow!("fila sem tarefas (NN-nome.md) em {}", self.cfg.queue_dir.display()));
        }
        let me = self.rc();
        let poller = tokio::task::spawn_local(async move { me.control_loop().await });
        let _cleanup = Cleanup { eng: self, poller };
        let result = match self.run_queue().await {
            Ok(ok) => Ok(ok),
            Err(Flow::Stop) => {
                let why = if self.budget.get() == Some(0) {
                    format!("Execução parcial (--next): {} tarefa(s) executada(s).", self.ran.get())
                } else {
                    "Execução parada pelo painel.".to_string()
                };
                self.s.notice("stopped", &format!("{why} Continue com: orq resume {}", self.s.dir.display()), "");
                Ok(true)
            }
            Err(Flow::Fatal(err)) => Err(err),
            Err(other) => Err(anyhow!("fluxo inesperado fora de uma tarefa: {other:?}")),
        };
        drop(_cleanup);
        tokio::task::yield_now().await; // os trabalhos abortados soltam o que seguravam (processos, tempo ativo)
        let ok = result?;
        self.s.healthy()?; // a última gravação também conta
        Ok(ok)
    }

    /// Trabalho em segundo plano (operador, /plan, narrador): nunca segura a fila e morre com a execução.
    pub(crate) fn spawn_background(&self, job: impl Future<Output = ()> + 'static) -> JoinHandle<()> {
        let handle = tokio::task::spawn_local(job);
        let mut background = self.background.borrow_mut();
        background.retain(|j| !j.is_finished());
        background.push(handle.abort_handle());
        handle
    }
}

/// O tempo ativo da tarefa corre só enquanto a chamada (ou a verificação) está de pé, mesmo se ela for cancelada.
pub(crate) struct ActiveGuard<'a> {
    store: &'a RunStore,
    task: &'a str,
}

impl<'a> ActiveGuard<'a> {
    pub(crate) fn start(store: &'a RunStore, task: &'a str) -> ActiveGuard<'a> {
        store.active_start(task);
        ActiveGuard { store, task }
    }
}

impl Drop for ActiveGuard<'_> {
    fn drop(&mut self) {
        self.store.active_stop(self.task);
    }
}

/// Fim da execução por qualquer caminho (fim da fila, `/stop`, erro, cancelamento): nada fica em segundo plano.
struct Cleanup<'a> {
    eng: &'a Engine,
    poller: JoinHandle<()>,
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        self.poller.abort();
        for job in self.eng.background.borrow_mut().drain(..) {
            job.abort();
        }
        for (_, job) in self.eng.redrafts.borrow_mut().drain() {
            job.abort();
        }
        for (_, job) in self.eng.narrations.borrow_mut().drain() {
            job.abort();
        }
        self.eng.settle_messages();
    }
}

/// Roda o motor: uma thread só (o estado do Engine é `Rc`/`RefCell`), com os trabalhos de segundo plano no mesmo laço.
pub fn block_on<T>(future: impl Future<Output = T>) -> T {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime do tokio");
    tokio::task::LocalSet::new().block_on(&rt, future)
}

/// As últimas `n` linhas de um arquivo, lendo só o fim dele.
pub fn tail_lines(path: &Path, n: usize) -> Vec<String> {
    use std::io::{Seek, SeekFrom};
    const WINDOW: u64 = 256 * 1024;
    let mut data = Vec::new();
    let read = std::fs::File::open(path).and_then(|mut fh| {
        let len = fh.metadata()?.len();
        fh.seek(SeekFrom::Start(len.saturating_sub(WINDOW)))?;
        fh.read_to_end(&mut data)
    });
    if read.is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&data);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

pub(crate) fn read_or(path: &Path, default: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|_| default.to_string())
}

pub(crate) fn write(path: &Path, text: &str) -> Result<()> {
    std::fs::write(path, text).with_context(|| format!("gravar {}", path.display()))
}
