//! Interface comum dos harnesses. Cada adaptador monta o argv, lê o stream JSON do CLI e devolve um CallResult;
//! o laço de tentativas (limite de uso, erro transitório, troca de conta) fica no motor, igual para todos.
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use crate::config::Role;

pub mod claude;
pub mod codex;
pub mod fake;
pub mod kiro;
pub mod opencode;
pub mod process;

pub use fake::FakeHarness;

static LIMIT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)usage limit|limit reached|hit your .*limit|rate.?limit|resets? (at )?[0-9]|quota exceeded").unwrap()
});
static TRANSIENT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)overloaded|\b529\b|\b5[0-9][0-9] |timed? ?out|ECONNRESET|network|temporarily unavailable").unwrap()
});
static SESSION_EXISTS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)already (in use|exists)").unwrap());

#[derive(Debug, Clone)]
pub struct CallRequest {
    pub role: Role,
    /// Nome da chamada (arquivos em calls/NAME.*).
    pub name: String,
    pub prompt: String,
    pub schema: Value,
    pub cwd: PathBuf,
    pub calls_dir: PathBuf,
    /// Conselho, operador e narrador: só leitura.
    pub read_only: bool,
    /// Sessão a retomar (resume) ou id pré-definido para a nova (claude).
    pub session_id: Option<String>,
    pub resume: bool,
    /// Segundos.
    pub timeout: f64,
    /// Acrescentado ao ambiente (bloqueio de push, tarefa).
    pub env: Vec<(String, String)>,
    pub account_dir: Option<String>,
    pub thinking: bool,
    /// `[roles.X] sandbox = "home"`: o processo não enxerga as credenciais do HOME.
    pub sandbox: bool,
    /// <run>/children: um marcador por grupo de processos vivo (ver process::kill_orphans).
    pub children_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallResult {
    pub output: Option<Value>,
    pub session_id: Option<String>,
    /// None = não informado pelo harness, distinto de custo zero.
    pub cost: Option<f64>,
    /// None | limit | transient | timeout | session_exists | no_output | background_killed | fatal
    pub error: Option<String>,
    pub message: String,
}

impl CallResult {
    pub fn fail(kind: &str, message: impl Into<String>) -> CallResult {
        CallResult { error: Some(kind.into()), message: message.into(), ..Default::default() }
    }
}

/// O que o agente fez, sem forma de log: a coluna "Ao vivo" do painel escreve a frase (tui/live.rs).
#[derive(Debug, Clone, PartialEq)]
pub enum Beat {
    Say(String),
    Think(String),
    /// `target`: arquivo, comando ou descrição; `note`: a descrição que o agente deu ao comando.
    Act { tool: String, target: String, note: String, id: String },
    /// A ação deste id terminou; vazio (harness sem id): a última.
    Done(String),
    Fail(String),
}

impl Beat {
    /// Da linha do stream, para os harnesses que só têm ela.
    pub fn from_line(line: &str) -> Option<Beat> {
        if let Some(act) = line.strip_prefix("› ") {
            let (tool, target) = act.split_once(' ').unwrap_or((act, ""));
            let tool = match tool {
                "$" => "Bash",
                "subagente:" => "Agent",
                "skill" => "Skill",
                "busca:" => "WebSearch",
                other => other,
            };
            return Some(Beat::Act { tool: tool.into(), target: target.into(), note: String::new(), id: String::new() });
        }
        if line.starts_with("✗ ") {
            return Some(Beat::Fail(String::new()));
        }
        if line.starts_with("· ") {
            return None; // consumo do kiro
        }
        Some(line.strip_prefix(THINKING).map_or_else(|| Beat::Say(line.into()), |t| Beat::Think(t.into())))
    }

    pub fn json(&self) -> Value {
        match self {
            Beat::Say(text) => json!({"kind": "say", "text": text}),
            Beat::Think(text) => json!({"kind": "think", "text": text}),
            Beat::Act { tool, target, note, id } => json!({"kind": "act", "tool": tool, "target": target, "note": note, "id": id}),
            Beat::Done(id) => json!({"kind": "done", "id": id}),
            Beat::Fail(id) => json!({"kind": "fail", "id": id}),
        }
    }
}

const THINKING: &str = "(pensando) ";

/// O que o harness devolve ao motor enquanto roda: linhas para o stream, a atividade para o painel e o id da
/// sessão assim que aparece.
pub struct Sink<'a> {
    pub on_line: &'a dyn Fn(&str),
    pub on_beat: &'a dyn Fn(Beat),
    pub on_session: &'a dyn Fn(&str),
}

impl Sink<'_> {
    /// As linhas de um evento, com o raciocínio incluído: ao stream ele só vai com `[ui] thinking`.
    pub fn lines(&self, lines: &[String], thinking: bool) {
        let mut said: Vec<&str> = Vec::new();
        for line in lines {
            if thinking || !line.starts_with(THINKING) {
                (self.on_line)(line);
            }
            match Beat::from_line(line) {
                Some(Beat::Say(_)) => said.push(line),
                Some(beat) => {
                    self.say(&mut said);
                    (self.on_beat)(beat);
                }
                None => {}
            }
        }
        self.say(&mut said);
    }

    fn say(&self, said: &mut Vec<&str>) {
        if !said.is_empty() {
            (self.on_beat)(Beat::Say(std::mem::take(said).join("\n")));
        }
    }
}

pub enum Harness {
    Claude,
    Codex,
    Opencode,
    Kiro,
    Fake(FakeHarness),
}

impl Harness {
    pub fn make(name: &str, base_dir: &Path) -> anyhow::Result<Harness> {
        Ok(match name {
            "claude" => Harness::Claude,
            "codex" => Harness::Codex,
            "opencode" => Harness::Opencode,
            "kiro" => Harness::Kiro,
            "fake" => Harness::Fake(FakeHarness::new(base_dir)),
            other => anyhow::bail!("harness desconhecido: {other}"),
        })
    }

    /// True: o motor escolhe o id da sessão nova (claude --session-id).
    pub fn preset_session_ids(&self) -> bool {
        matches!(self, Harness::Claude | Harness::Fake(_))
    }

    pub async fn call(&self, req: &CallRequest, sink: &Sink<'_>) -> CallResult {
        match self {
            Harness::Claude => claude::call(req, sink).await,
            Harness::Codex => codex::call(req, sink).await,
            Harness::Opencode => opencode::call(req, sink).await,
            Harness::Kiro => kiro::call(req, sink).await,
            Harness::Fake(fake) => fake.call(req, sink).await,
        }
    }

    /// argv da sessão interativa (wizard e refinamento).
    pub fn interactive_argv(&self, role: &Role, prompt: &str) -> Vec<String> {
        let own = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let effort = format!("model_reasoning_effort={}", role.effort);
        match self {
            Harness::Claude => own(&["claude", "--model", &role.model, "--effort", &role.effort, prompt]),
            Harness::Codex => own(&["codex", "-m", &role.model, "-c", &effort, prompt]),
            Harness::Opencode => own(&["opencode", "-m", &role.model, "--prompt", prompt]),
            Harness::Kiro => {
                let mut argv = own(&["kiro-cli", "chat", "--model", &role.model]);
                if !matches!(role.effort.as_str(), "" | "default" | "-") {
                    argv.extend(own(&["--effort", &role.effort]));
                }
                argv.push(prompt.to_string());
                argv
            }
            Harness::Fake(_) => own(&["sh", "-c", "printf \"%s\\n\" \"$1\"", "fake-wizard", prompt]),
        }
    }
}

/// Credenciais do HOME que um agente não precisa para trabalhar no repositório. As do próprio harness ficam.
const SANDBOX_HIDE: [&str; 10] = [
    ".ssh", ".gnupg", ".aws", ".kube", ".config/gh", ".config/gcloud", ".docker/config.json", ".netrc",
    ".git-credentials", ".npmrc",
];

/// `sandbox = "home"`: o mesmo sistema de arquivos e a mesma worktree, com as credenciais do HOME escondidas
/// (diretório vira tmpfs vazio, arquivo vira /dev/null) e sem agente SSH nem keyring. Custo: `git fetch` de
/// repositório privado e `npm install` de registro privado deixam de funcionar dentro da sessão.
pub fn sandboxed(argv: Vec<String>, on: bool) -> Vec<String> {
    if !on {
        return argv;
    }
    let home = crate::config::expand_user("~");
    let mut args: Vec<String> = ["bwrap", "--dev-bind", "/", "/", "--die-with-parent"].map(String::from).to_vec();
    for rel in SANDBOX_HIDE {
        let p = home.join(rel);
        let path = p.to_string_lossy().into_owned();
        if p.is_dir() {
            args.extend(["--tmpfs".to_string(), path]);
        } else if p.exists() {
            args.extend(["--ro-bind".to_string(), "/dev/null".to_string(), path]);
        }
    }
    args.extend(["--unsetenv", "SSH_AUTH_SOCK", "--unsetenv", "DBUS_SESSION_BUS_ADDRESS", "--"].map(String::from));
    args.extend(argv);
    args
}

pub fn classify(text: &str) -> Option<&'static str> {
    if SESSION_EXISTS_RE.is_match(text) {
        Some("session_exists")
    } else if LIMIT_RE.is_match(text) {
        Some("limit")
    } else if TRANSIENT_RE.is_match(text) {
        Some("transient")
    } else {
        None
    }
}

/// Texto de um valor JSON, em uma linha, cortado em `n` caracteres.
pub fn clip(v: &Value, n: usize) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => crate::val::clip(s, n),
        other => crate::val::clip(&other.to_string(), n),
    }
}

pub fn shorten_paths(line: &str, cwd: &Path, run_dir: &Path) -> String {
    line.replace(&format!("{}/", run_dir.display()), "run/").replace(&format!("{}/", cwd.display()), "")
}

/// Uma ferramenta chamada, em uma linha (mesma forma para todos os harnesses).
pub fn tool_line(name: &str, inp: &Value) -> Option<String> {
    let text = |keys: &[&str]| keys.iter().find_map(|k| inp.get(*k).and_then(Value::as_str).filter(|s| !s.is_empty())).unwrap_or("");
    Some(match name {
        "Bash" | "shell" | "bash" | "command_execution" => format!("$ {}", crate::val::clip(text(&["command", "cmd"]), 220)),
        "Read" | "Write" | "Edit" | "NotebookEdit" | "read" | "write" | "edit" => {
            format!("{name} {}", text(&["file_path", "filePath", "path", "notebook_path"]))
        }
        "Grep" | "Glob" | "grep" | "glob" => {
            let at = text(&["path"]);
            format!("{name} {}{}", text(&["pattern"]), if at.is_empty() { String::new() } else { format!(" em {at}") })
        }
        "Agent" | "Task" | "task" => format!("subagente: {}", text(&["description"])),
        "Skill" => format!("skill {}", text(&["skill"])),
        "TodoWrite" | "StructuredOutput" | "todowrite" => return None,
        _ => {
            let shown = if inp.is_null() { "{}".to_string() } else { inp.to_string() };
            format!("{name} {}", crate::val::clip(&shown, 120))
        }
    })
}

/// O render é cosmético: um evento inesperado vira uma linha de aviso, nunca derruba a chamada.
pub fn lines_of(text: &str) -> Vec<String> {
    text.split('\n').filter(|l| !l.trim().is_empty()).map(str::to_string).collect()
}
