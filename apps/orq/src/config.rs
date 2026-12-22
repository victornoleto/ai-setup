//! Configuração em camadas, da mais fraca para a mais forte:
//! orq.toml global → <fila>/orq.toml (ou queue.conf legado) → variáveis ORQ_* → flags.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Result, anyhow, bail};
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::val::{py, truthy};

pub const ROLES: [&str; 8] = ["planner", "executor", "reviewer", "voter", "tiebreak", "operator", "wizard", "narrator"];
pub const HARNESSES: [&str; 5] = ["claude", "codex", "opencode", "kiro", "fake"];

const GLOBAL_TOML: &str = include_str!("../orq.toml");

/// `ORQ_HOME` aponta para uma pasta com orq.toml, prompts/ e schemas/ próprios; sem ela valem os embutidos.
pub fn orq_home() -> Option<PathBuf> {
    std::env::var_os("ORQ_HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn global_toml() -> String {
    orq_home()
        .and_then(|home| std::fs::read_to_string(home.join("orq.toml")).ok())
        .unwrap_or_else(|| GLOBAL_TOML.to_string())
}

/// Nome legado (queue.conf / ambiente) → caminho no TOML.
fn legacy_path(name: &str) -> Option<Vec<String>> {
    let fixed: &[&str] = match name {
        "ORQ_ACCOUNT" => &["accounts", "claude", "default"],
        "ORQ_FALLBACK_ACCOUNT" => &["accounts", "claude", "fallback"],
        "ORQ_ACCOUNT_DIR_1" => &["accounts", "claude", "dirs", "1"],
        "ORQ_ACCOUNT_DIR_2" => &["accounts", "claude", "dirs", "2"],
        "ORQ_VOTERS" => &["roles", "voter", "count"],
        "ORQ_MAX_CYCLES" => &["loop", "max_cycles"],
        "ORQ_MAX_DECISION_ROUNDS" => &["loop", "max_decision_rounds"],
        "ORQ_ON_FAIL" => &["loop", "on_fail"],
        "ORQ_MAX_TASK_TIME" => &["loop", "max_task_time"],
        "ORQ_MAX_RUN_COST" => &["loop", "max_run_cost"],
        "ORQ_CALL_TIMEOUT" => &["time", "call_timeout"],
        "ORQ_LIMIT_MAX_WAIT" => &["time", "limit_max_wait"],
        "ORQ_LIMIT_POLL" => &["time", "limit_poll"],
        "ORQ_REPO" => &["run", "repo"],
        "ORQ_RULES_FILE" => &["run", "rules_file"],
        "ORQ_STREAM" => &["ui", "stream"],
        "ORQ_STREAM_THINKING" => &["ui", "thinking"],
        "ORQ_TEST_FORCE_CHANGES" => &["test", "force_changes"],
        _ => {
            let rest = name.strip_prefix("ORQ_")?;
            for role in ROLES {
                for key in ["model", "effort", "account", "harness"] {
                    if rest == format!("{}_{}", role.to_uppercase(), key.to_uppercase()) {
                        return Some(vec!["roles".into(), role.into(), key.into()]);
                    }
                }
            }
            return None;
        }
    };
    Some(fixed.iter().map(|p| p.to_string()).collect())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Role {
    pub name: String,
    pub harness: String,
    pub model: String,
    pub effort: String,
    /// Só o claude usa (CLAUDE_CONFIG_DIR).
    pub account: String,
    pub count: usize,
    /// off | home (esconde as credenciais do HOME; ver harness::process::sandboxed).
    pub sandbox: String,
}

impl Role {
    pub fn label(&self) -> String {
        format!("{}:{} {}", self.harness, self.model, self.effort)
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub raw: Value,
    pub queue_dir: PathBuf,
    pub roles: BTreeMap<String, Role>,
}

#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub account: Option<String>,
    pub repo: Option<String>,
}

impl Config {
    pub fn get(&self, path: &[&str]) -> Option<&Value> {
        path.iter().try_fold(&self.raw, |node, p| node.as_object()?.get(*p))
    }

    fn text(&self, path: &[&str]) -> String {
        self.get(path).filter(|v| truthy(v)).map(py).unwrap_or_default()
    }

    pub fn flag(&self, path: &[&str], default: bool) -> bool {
        self.get(path).map_or(default, truthy)
    }

    pub fn repo(&self) -> PathBuf {
        let repo = self.text(&["run", "repo"]);
        resolve(Path::new(if repo.is_empty() { "." } else { &repo }))
    }

    /// A configuração de uma tarefa: `[tasks.<id>]` troca repo, rules_file e verify.
    pub fn task_config(&self, task_id: &str) -> Config {
        let over = self.get(&["tasks", task_id]).cloned().unwrap_or_else(|| json!({}));
        let mut run = Map::new();
        for key in ["repo", "rules_file"] {
            if let Some(v) = over.get(key) {
                run.insert(key.into(), v.clone());
            }
        }
        if let Some(repo) = run.get("repo").and_then(Value::as_str) {
            let path = resolve(&self.queue_dir.join(expand_user(repo)));
            run.insert("repo".into(), json!(path.to_string_lossy()));
        }
        let verify = over.get("verify").cloned().unwrap_or_else(|| json!({}));
        let raw = deep_merge(&self.raw, &json!({"run": run, "verify": verify}));
        Config { raw, queue_dir: self.queue_dir.clone(), roles: self.roles.clone() }
    }

    pub fn task_ids(&self) -> Vec<String> {
        self.get(&["tasks"]).and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default()
    }

    pub fn repos(&self) -> Vec<PathBuf> {
        let mut set: BTreeSet<PathBuf> = self.task_ids().iter().map(|t| self.task_config(t).repo()).collect();
        set.insert(self.repo());
        set.into_iter().collect()
    }

    fn int(&self, path: &[&str], default: i64) -> i64 {
        match self.get(path) {
            Some(Value::String(text)) => text.trim().parse().unwrap_or(default),
            Some(v) => v.as_i64().unwrap_or(default),
            None => default,
        }
    }

    pub fn max_cycles(&self) -> i64 {
        self.int(&["loop", "max_cycles"], 3)
    }

    pub fn max_decision_rounds(&self) -> i64 {
        self.int(&["loop", "max_decision_rounds"], 5)
    }

    pub fn on_fail(&self) -> String {
        self.get(&["loop", "on_fail"]).map(py).unwrap_or_else(|| "stop".into())
    }

    fn duration(&self, path: &[&str], default: &str) -> Result<u64> {
        parse_duration(&self.get(path).map(py).unwrap_or_else(|| default.into()))
    }

    /// Tempo ativo por tarefa antes de perguntar ao usuário; 0 = sem limite.
    pub fn max_task_seconds(&self) -> u64 {
        self.duration(&["loop", "max_task_time"], "0").unwrap_or(0)
    }

    /// Segundos entre duas atualizações da mensagem do narrador durante uma fase; 0 = só no fim dela.
    pub fn narrator_every(&self) -> u64 {
        self.duration(&["narrator", "every"], "5m").unwrap_or(300)
    }

    /// US$ estimados da execução antes de perguntar ao usuário; 0 = sem limite.
    pub fn max_run_cost(&self) -> f64 {
        match self.get(&["loop", "max_run_cost"]) {
            Some(Value::String(text)) => text.trim().parse().unwrap_or(0.0),
            Some(v) => v.as_f64().unwrap_or(0.0),
            None => 0.0,
        }
    }

    pub fn voters(&self) -> usize {
        self.roles.get("voter").map_or(1, |r| r.count)
    }

    pub fn verify_command(&self) -> String {
        self.text(&["verify", "command"]).trim().to_string()
    }

    pub fn verify_timeout(&self) -> u64 {
        self.duration(&["verify", "timeout"], "30m").unwrap_or(1800)
    }

    pub fn intervene(&self) -> bool {
        self.flag(&["intervene", "enabled"], true)
    }

    /// `decision_timeout` ou `reminder`, em segundos.
    pub fn intervene_seconds(&self, key: &str) -> u64 {
        let default = if key == "decision_timeout" { "1h" } else { "2h" };
        self.duration(&["intervene", key], default).unwrap_or(3600)
    }

    /// `[time] call_timeout | limit_max_wait | limit_poll`, em segundos.
    pub fn seconds(&self, key: &str) -> u64 {
        self.duration(&["time", key], "0").unwrap_or(0)
    }

    pub fn account_dir(&self, account: &str) -> Result<String> {
        let dirs = self.get(&["accounts", "claude", "dirs"]).and_then(Value::as_object);
        match dirs.and_then(|d| d.get(account)) {
            Some(dir) => Ok(expand_user(&py(dir)).to_string_lossy().into_owned()),
            None => {
                let known: Vec<&str> = dirs.map(|d| d.keys().map(String::as_str).collect()).unwrap_or_default();
                bail!("conta inválida: '{account}' (contas: {})", known.join(", "))
            }
        }
    }

    /// CLAUDE_CONFIG_DIR da conta, ou None quando ela é o diretório padrão (~/.claude): apontar para ele troca
    /// ~/.claude.json por ~/.claude/.claude.json, outra configuração (MCPs, pastas confiáveis, onboarding).
    pub fn claude_config_env(&self, account: &str) -> Result<Option<String>> {
        let path = self.account_dir(account)?;
        let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        Ok(if real(Path::new(&path)) == real(&expand_user("~/.claude")) { None } else { Some(path) })
    }

    pub fn fallback_account(&self) -> String {
        self.text(&["accounts", "claude", "fallback"])
    }

    pub fn rules_text(&self) -> Result<String> {
        let file = self.text(&["run", "rules_file"]);
        if file.is_empty() {
            return Ok("(nenhuma)".into());
        }
        let path = self.queue_dir.join(&file); // caminho absoluto substitui o da fila
        if !path.is_file() {
            bail!("arquivo de regras não existe: {}", path.display());
        }
        Ok(std::fs::read_to_string(&path)?)
    }
}

/// Caminho absoluto com os symlinks resolvidos; se ainda não existe, só absoluto.
pub fn resolve(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

pub fn expand_user(path: &str) -> PathBuf {
    let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    match path {
        "~" => home(),
        _ => match path.strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None => PathBuf::from(path),
        },
    }
}

/// '4h' '30m' '90s' '120' → segundos.
pub fn parse_duration(v: &str) -> Result<u64> {
    let text = v.trim();
    let (digits, unit) = match text.chars().last() {
        Some(c @ ('h' | 'm' | 's')) => (&text[..text.len() - 1], c),
        _ => (text, 's'),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        bail!("duração inválida: {v:?}");
    }
    let n: u64 = digits.parse().map_err(|_| anyhow!("duração inválida: {v:?}"))?;
    Ok(n * match unit {
        'h' => 3600,
        'm' => 60,
        _ => 1,
    })
}

pub fn deep_merge(base: &Value, over: &Value) -> Value {
    let (Some(base_map), Some(over_map)) = (base.as_object(), over.as_object()) else {
        return over.clone();
    };
    let mut out = base_map.clone();
    for (k, v) in over_map {
        let merged = match out.get(k) {
            Some(old) if old.is_object() && v.is_object() => deep_merge(old, v),
            _ => v.clone(),
        };
        out.insert(k.clone(), merged);
    }
    Value::Object(out)
}

fn set_path(root: &mut Value, path: &[String], value: Value) {
    let mut node = root;
    for p in &path[..path.len() - 1] {
        let map = node.as_object_mut().expect("nó da configuração é tabela");
        node = map.entry(p.clone()).or_insert_with(|| json!({}));
        if !node.is_object() {
            *node = json!({});
        }
    }
    node.as_object_mut().expect("nó da configuração é tabela").insert(path[path.len() - 1].clone(), value);
}

fn coerce(path: &[String], value: &str) -> Result<Value> {
    Ok(match path[path.len() - 1].as_str() {
        key @ ("count" | "max_cycles" | "max_decision_rounds") => {
            json!(value.trim().parse::<i64>().map_err(|_| anyhow!("{key}: número inválido: {value:?}"))?)
        }
        "thinking" | "force_changes" => json!(!matches!(value, "" | "0" | "false")),
        _ => json!(value),
    })
}

pub fn legacy_to_toml<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Value> {
    let mut out = json!({});
    for (k, v) in pairs {
        if let Some(path) = legacy_path(k) {
            set_path(&mut out, &path, coerce(&path, v)?);
        }
    }
    Ok(out)
}

/// queue.conf legado: só `ORQ_X=valor` simples (aspas opcionais, comentários ignorados).
pub fn parse_queue_conf(text: &str) -> Vec<(String, String)> {
    let re = Regex::new(r"^\s*(?:export\s+)?(ORQ_[A-Z0-9_]+)=(.*)$").unwrap();
    let mut pairs: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let Some(m) = re.captures(line) else { continue };
        let mut val = m[2].split(" #").next().unwrap_or("").trim();
        let bytes = val.as_bytes();
        if bytes.len() >= 2 && bytes[0] == bytes[bytes.len() - 1] && (bytes[0] == b'"' || bytes[0] == b'\'') {
            val = &val[1..val.len() - 1];
        }
        pairs.retain(|(k, _)| k != &m[1]);
        pairs.push((m[1].to_string(), val.to_string()));
    }
    pairs
}

/// Entradas de `dir` cujo nome casa com `[0-9]*.md`, em ordem.
fn numbered(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            name.ends_with(".md") && name.as_bytes().first().is_some_and(u8::is_ascii_digit)
        })
        .collect();
    out.sort();
    out
}

/// As tarefas de uma fila: arquivos `NN-nome.md`, em ordem.
pub fn task_files(queue_dir: &Path) -> Vec<PathBuf> {
    numbered(queue_dir).into_iter().filter(|p| p.is_file()).collect()
}

/// O id de uma tarefa: o nome do arquivo sem `.md`.
pub fn stem(path: &Path) -> String {
    path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Aceita a pasta da atividade (com orq/ dentro) ou a própria pasta da fila. `orq/orq.toml` (o `orq new` sempre
/// cria) decide mesmo que a atividade tenha documentos numerados.
pub fn resolve_queue_dir(path: &Path) -> PathBuf {
    let p = resolve(path);
    let inner = p.join("orq");
    if inner.join("orq.toml").is_file() || (inner.is_dir() && numbered(&p).is_empty()) { inner } else { p }
}

pub fn git_toplevel(path: &Path) -> Option<PathBuf> {
    let out = Command::new("git").arg("-C").arg(path).args(["rev-parse", "--show-toplevel"]).output().ok()?;
    out.status.success().then(|| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

fn parse_toml(text: &str, what: &Path) -> Result<Value> {
    toml::from_str::<Value>(text).map_err(|e| anyhow!("{}: TOML inválido: {e}", what.display()))
}

/// `env`: None lê o ambiente do processo.
pub fn load(queue_dir: Option<&Path>, flags: &Flags, env: Option<&HashMap<String, String>>) -> Result<Config> {
    let cwd = std::env::current_dir()?;
    let mut raw = parse_toml(&global_toml(), Path::new("orq.toml global"))?;
    let qd = queue_dir.map(resolve).unwrap_or_else(|| cwd.clone());
    if queue_dir.is_some() {
        let (toml_file, conf_file) = (qd.join("orq.toml"), qd.join("queue.conf"));
        if toml_file.is_file() {
            raw = deep_merge(&raw, &parse_toml(&std::fs::read_to_string(&toml_file)?, &toml_file)?);
        } else if conf_file.is_file() {
            let pairs = parse_queue_conf(&std::fs::read_to_string(&conf_file)?);
            raw = deep_merge(&raw, &legacy_to_toml(pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())))?);
        }
    }
    let process_env: HashMap<String, String>;
    let env = match env {
        Some(env) => env,
        None => {
            process_env = std::env::vars().collect();
            &process_env
        }
    };
    let mut vars: Vec<(&str, &str)> =
        env.iter().filter(|(k, _)| k.starts_with("ORQ_")).map(|(k, v)| (k.as_str(), v.as_str())).collect();
    vars.sort();
    raw = deep_merge(&raw, &legacy_to_toml(vars)?);
    if let Some(account) = flags.account.as_deref().filter(|a| !a.is_empty()) {
        // --account vale para todo papel que não fixa a conta no TOML da fila.
        raw = deep_merge(&raw, &json!({"accounts": {"claude": {"default": account}}}));
    }
    if let Some(repo) = flags.repo.as_deref().filter(|r| !r.is_empty()) {
        raw = deep_merge(&raw, &json!({"run": {"repo": repo}}));
    }

    let repo = raw.pointer("/run/repo").and_then(Value::as_str).unwrap_or("").to_string();
    let repo_path = if repo.is_empty() {
        git_toplevel(&qd).unwrap_or(cwd)
    } else {
        resolve(&qd.join(expand_user(&repo)))
    };
    raw = deep_merge(&raw, &json!({"run": {"repo": repo_path.to_string_lossy()}}));
    from_raw(raw, &qd)
}

fn text_field(table: &Value, key: &str) -> String {
    table.get(key).filter(|v| truthy(v)).map(py).unwrap_or_default()
}

/// Valida a configuração efetiva salva, sem reler ambiente ou arquivos da fila.
pub fn from_raw(raw: Value, queue_dir: &Path) -> Result<Config> {
    let mut raw = raw;
    if raw.pointer("/roles/narrator").is_none() {
        // execução criada antes de o papel existir: vale o padrão global
        let global = parse_toml(&global_toml(), Path::new("orq.toml global"))?;
        if let Some(narrator) = global.pointer("/roles/narrator") {
            raw = deep_merge(&raw, &json!({"roles": {"narrator": narrator}}));
        }
    }
    let mut cfg = Config { raw, queue_dir: queue_dir.to_path_buf(), roles: BTreeMap::new() };
    let default_account = cfg.get(&["accounts", "claude", "default"]).map(py).unwrap_or_else(|| "1".into());
    let null = Value::Null;
    for name in ROLES {
        let r = cfg.get(&["roles", name]).unwrap_or(&null);
        let missing: Vec<&str> = ["harness", "model", "effort"].into_iter().filter(|k| text_field(r, k).is_empty()).collect();
        if !missing.is_empty() {
            bail!("papel {name}: falta {} no orq.toml", missing.join(", "));
        }
        let harness = text_field(r, "harness");
        if !HARNESSES.contains(&harness.as_str()) {
            bail!("papel {name}: harness '{harness}' desconhecido ({})", HARNESSES.join(", "));
        }
        let account = Some(text_field(r, "account")).filter(|a| !a.is_empty()).unwrap_or_else(|| default_account.clone());
        let count = match r.get("count") {
            None => 1,
            Some(v) => v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()).ok_or_else(|| anyhow!("papel {name}: count inválido"))?,
        };
        let sandbox = r.get("sandbox").map(py).unwrap_or_else(|| "off".into());
        if !["off", "home"].contains(&sandbox.as_str()) {
            bail!("papel {name}: sandbox '{sandbox}' inválido (off, home)");
        }
        let role = Role {
            name: name.into(), harness: harness.clone(), model: text_field(r, "model"), effort: text_field(r, "effort"),
            account, count: count.max(0) as usize, sandbox,
        };
        if harness == "claude" {
            cfg.account_dir(&role.account)?;
        }
        cfg.roles.insert(name.into(), role);
    }
    for key in ["call_timeout", "limit_max_wait", "limit_poll"] {
        let value = cfg.get(&["time", key]).map(py).ok_or_else(|| anyhow!("time.{key}: falta no orq.toml"))?;
        parse_duration(&value)?;
    }
    // valida já no load
    cfg.duration(&["verify", "timeout"], "30m")?;
    cfg.duration(&["intervene", "decision_timeout"], "1h")?;
    cfg.duration(&["intervene", "reminder"], "2h")?;
    cfg.duration(&["loop", "max_task_time"], "0")?;
    cfg.duration(&["plan", "approve_timeout"], "30m")?;
    if !["stop", "continue"].contains(&cfg.on_fail().as_str()) {
        bail!("loop.on_fail inválido: {}", cfg.on_fail());
    }
    if cfg.voters() < 1 || cfg.max_cycles() < 1 || cfg.max_decision_rounds() < 1 {
        bail!("votantes, ciclos e rodadas devem ser positivos");
    }
    if cfg.max_run_cost() < 0.0 {
        bail!("loop.max_task_time e loop.max_run_cost não podem ser negativos (0 desliga)");
    }
    let tasks = match cfg.get(&["tasks"]) {
        None => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => bail!("tasks deve ser uma tabela"),
    };
    let id_re = Regex::new(r"^[0-9][A-Za-z0-9_-]*$").unwrap();
    for (tid, over) in &tasks {
        let Some(over_map) = over.as_object().filter(|_| id_re.is_match(tid)) else {
            bail!("tasks.{tid}: tarefa inválida");
        };
        if over_map.keys().any(|k| !["repo", "rules_file", "verify"].contains(&k.as_str())) {
            bail!("tasks.{tid}: campos desconhecidos");
        }
        for key in ["repo", "rules_file"] {
            if let Some(v) = over_map.get(key) {
                if v.as_str().is_none_or(|text| text.trim().is_empty()) {
                    bail!("tasks.{tid}.{key}: caminho vazio ou inválido");
                }
            }
        }
        let empty = json!({});
        let verify = over_map.get("verify").unwrap_or(&empty);
        let Some(verify_map) = verify.as_object().filter(|m| m.keys().all(|k| ["command", "timeout"].contains(&k.as_str()))) else {
            bail!("tasks.{tid}.verify: campos inválidos");
        };
        if verify_map.get("command").is_some_and(|c| !c.is_string()) {
            bail!("tasks.{tid}.verify.command: deve ser texto");
        }
        cfg.task_config(tid).duration(&["verify", "timeout"], "30m")?;
    }
    Ok(cfg)
}
