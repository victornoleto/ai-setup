//! `orq new <atividade>`: cria <atividade>/orq/ com os modelos e abre o harness do papel wizard, em sessão
//! interativa, com a skill orq-setup. `orq check`: confere a fila antes de rodar.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use anyhow::Result;
use regex::Regex;

use crate::assets;
use crate::config::{self, Config, Flags, stem, task_files};
use crate::context::title;
use crate::harness::Harness;

const BIG_TASK: usize = 6000;
static READY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)pronto quando|verific").unwrap());
static BRANCH_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Branch:\s*`([^`<>]+)`").unwrap());

pub fn bin(harness: &str) -> Option<&'static str> {
    Some(match harness {
        "claude" => "claude",
        "codex" => "codex",
        "opencode" => "opencode",
        "kiro" => "kiro-cli",
        _ => return None,
    })
}

fn in_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

fn git_out(repo: &Path, args: &[&str]) -> String {
    Command::new("git").arg("-C").arg(repo).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Cria <atividade>/orq/ com orq.toml e regras.md dos modelos (sem sobrescrever).
pub fn scaffold(activity: &Path, repo: &Path) -> Result<PathBuf> {
    let q = activity.join("orq");
    std::fs::create_dir_all(&q)?;
    if !q.join("orq.toml").exists() {
        std::fs::write(q.join("orq.toml"), assets::read("defaults/orq.toml")?)?;
    }
    if !q.join("regras.md").exists() {
        let rules = assets::render(&assets::read("defaults/regras.md")?, &[("REPO", repo.display().to_string()), ("ACTIVITY", activity.display().to_string())]);
        std::fs::write(q.join("regras.md"), rules)?;
    }
    Ok(q)
}

pub fn wizard_prompt(activity: &Path, q: &Path, cfg: &Config) -> String {
    let roles: Vec<String> = cfg.roles.iter().filter(|(n, _)| !matches!(n.as_str(), "wizard" | "operator")).map(|(n, r)| format!("{n}: {}", r.label())).collect();
    let exists: Vec<String> = task_files(q).iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
    let state = if exists.is_empty() {
        "A fila ainda não tem tarefas.".to_string()
    } else {
        format!("A fila já tem {} tarefa(s) ({}): revise com o usuário em vez de começar do zero.", exists.len(), exists.join(", "))
    };
    format!(
        "Use a skill orq-setup para montar a fila do orq.\n\nAtividade (contexto): {}\nFila (destino): {}\nRepositório: {}\n{state}\n\
         Padrão dos papéis (orq.toml global): {}.\n\nComece lendo a pasta da atividade e as instruções do repositório; depois, \
         uma pergunta por vez.",
        activity.display(), q.display(), cfg.repo().display(), roles.join("; ")
    )
}

/// A sessão interativa de um papel (wizard), no terminal do usuário. → o código de saída.
pub fn interactive(cfg: &Config, role_name: &str, prompt: &str, cwd: &Path) -> Result<i32> {
    let role = &cfg.roles[role_name];
    let argv = Harness::make(&role.harness, &cfg.queue_dir)?.interactive_argv(role, prompt);
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).current_dir(cwd);
    if role.harness == "claude" {
        if let Some(dir) = cfg.claude_config_env(&role.account)? {
            cmd.env("CLAUDE_CONFIG_DIR", dir);
        }
    }
    let status = cmd.status().map_err(|e| anyhow::anyhow!("não foi possível iniciar {}: {e}", argv[0]))?;
    Ok(status.code().unwrap_or(1))
}

pub fn new(activity: &Path, repo_flag: Option<&str>) -> Result<i32> {
    std::fs::create_dir_all(activity)?;
    let activity = config::resolve(activity);
    let repo = match repo_flag {
        Some(repo) => config::resolve(Path::new(repo)),
        None => config::git_toplevel(&activity).map_or_else(std::env::current_dir, Ok)?,
    };
    let q = scaffold(&activity, &repo)?;
    let cfg = config::load(Some(&q), &Flags { repo: repo_flag.map(|_| repo.to_string_lossy().into_owned()), ..Default::default() }, None)?;
    println!("orq new: {}\nwizard: {} (interativo). Ao sair, rode: orq check {}\n", q.display(), cfg.roles["wizard"].label(), activity.display());
    let rc = interactive(&cfg, "wizard", &wizard_prompt(&activity, &q, &cfg), &cfg.repo())?;
    if rc == 0 && !task_files(&q).is_empty() {
        println!();
        return Ok(check(&activity));
    }
    Ok(rc)
}

#[derive(Debug, Default)]
pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub info: Vec<String>,
}

pub fn inspect(path: &Path) -> Report {
    let mut r = Report::default();
    let q = config::resolve_queue_dir(path);
    let cfg = match config::load(Some(&q), &Flags::default(), None) {
        Ok(cfg) => cfg,
        Err(e) => {
            r.errors.push(format!("config: {e}"));
            return r;
        }
    };
    let tasks = task_files(&q);
    if tasks.is_empty() {
        r.errors.push(format!("nenhuma tarefa (NN-nome.md) em {}", q.display()));
    }
    for t in &tasks {
        let name = t.file_name().unwrap_or_default().to_string_lossy();
        let body = std::fs::read_to_string(t).unwrap_or_default();
        let size = body.chars().count();
        if body.trim().is_empty() {
            r.errors.push(format!("{name} está vazia"));
        } else if size > BIG_TASK {
            r.warnings.push(format!("{name} tem {size} caracteres: dividir para conquistar (duas tarefas?)"));
        }
        if body.contains("<…>") {
            r.warnings.push(format!("{name} ainda tem marcador <…> do modelo"));
        }
        if !body.trim().is_empty() && !READY_RE.is_match(&body) {
            r.warnings.push(format!("{name} não diz quando está pronta: acrescente 'Pronto quando' ou 'Verificar'"));
        }
    }
    let mut rules_branch = String::new();
    match cfg.rules_text() {
        Ok(rules) => {
            if ["<branch>", "<o que", "<comandos"].iter().any(|m| rules.contains(m)) {
                r.warnings.push("regras.md ainda tem marcadores <…> do modelo".into());
            }
            rules_branch = BRANCH_RE.captures(&rules).map_or(String::new(), |m| m[1].trim().to_string());
        }
        Err(e) => r.errors.push(e.to_string()),
    }
    let verify = cfg.verify_command();
    if !verify.is_empty() {
        r.info.push(format!("verificação automática: `{verify}` (timeout {})", cfg.get(&["verify", "timeout"]).map(crate::val::py).unwrap_or_else(|| "30m".into())));
    } else if tasks.iter().any(|t| cfg.task_config(&stem(t)).verify_command().is_empty()) {
        r.warnings.push(
            "sem [verify] command: o revisor roda a suíte por conta própria a cada ciclo (caro). No orq.toml da fila: [verify] \
             command = \"make test\" (ou o comando curto que vale para toda tarefa)".into());
    }
    for (name, role) in &cfg.roles {
        if let Some(program) = bin(&role.harness).filter(|p| !in_path(p)) {
            let msg = format!("papel {name}: `{program}` não está no PATH");
            // wizard e narrador não seguram a fila
            if matches!(name.as_str(), "wizard" | "narrator") { r.warnings.push(msg) } else { r.errors.push(msg) }
        }
    }
    let repo = cfg.repo();
    if config::git_toplevel(&repo).is_none() {
        r.errors.push(format!("{} não é um repositório git", repo.display()));
    } else {
        if let Ok(rel) = q.strip_prefix(&repo) {
            let ignored = Command::new("git").arg("-C").arg(&repo).args(["check-ignore", "-q"]).arg(rel).status().is_ok_and(|s| s.success());
            if !ignored {
                r.warnings.push(format!(
                    "a fila ({}) está dentro do repositório e não é ignorada pelo git: os arquivos dela (e runs/) sujam a árvore e \
                     bloqueiam a primeira tarefa", rel.display()));
            }
        }
        if !git_out(&repo, &["status", "--porcelain"]).is_empty() {
            r.warnings.push("árvore suja agora: a primeira tarefa fica bloqueada se continuar assim".into());
        }
        let branch = git_out(&repo, &["branch", "--show-current"]);
        let shown = if branch.is_empty() { "(destacada)" } else { &branch };
        r.info.push(format!("repositório {} · branch {shown}", repo.display()));
        if !rules_branch.is_empty() && rules_branch != branch {
            r.warnings.push(format!(
                "regras.md pede a branch `{rules_branch}` e o repositório está em `{shown}`: troque antes de rodar, ou a primeira \
                 sessão vai trocar"));
        }
    }
    let task_ids: Vec<String> = tasks.iter().map(|t| stem(t)).collect();
    for tid in cfg.task_ids() {
        if !task_ids.contains(&tid) {
            r.errors.push(format!("tasks.{tid}: arquivo da tarefa não existe"));
            continue;
        }
        let task_cfg = cfg.task_config(&tid);
        if let Err(e) = task_cfg.rules_text() {
            r.errors.push(e.to_string());
        }
        let task_repo = task_cfg.repo();
        if config::git_toplevel(&task_repo).is_none() {
            r.errors.push(format!("{tid}: {} não é um repositório git", task_repo.display()));
        } else if task_repo != repo {
            r.info.push(format!("{tid}: repositório {}", task_repo.display()));
            if !git_out(&task_repo, &["status", "--porcelain"]).is_empty() {
                r.warnings.push(format!("{tid}: árvore suja em {}", task_repo.display()));
            }
        }
        if task_cfg.verify_command() != verify {
            r.info.push(format!("{tid}: verificação `{}`", task_cfg.verify_command()));
        }
    }
    for name in ["planner", "executor", "reviewer", "voter", "tiebreak"] {
        let role = &cfg.roles[name];
        let extra = if name == "voter" { format!(" ×{}", role.count) } else { String::new() };
        let account = if role.harness == "claude" { format!(" · conta {}", role.account) } else { String::new() };
        r.info.push(format!("{name}: {}{extra}{account}", role.label()));
    }
    r.info.extend(tasks.iter().map(|t| format!("{} — {}", stem(t), title(t))));
    r
}

pub fn check(path: &Path) -> i32 {
    let r = inspect(path);
    for line in &r.info {
        println!("  {line}");
    }
    for w in &r.warnings {
        println!("AVISO  {w}");
    }
    for e in &r.errors {
        println!("ERRO   {e}");
    }
    if !r.errors.is_empty() {
        println!("fila com erro: corrija antes de rodar");
        return 1;
    }
    println!("ok. Rode: orq run {}", path.display());
    0
}
