//! Avisos: ntfy (celular; https://ntfy.sh) e notify-send (desktop). A configuração fica fora do repositório, em
//! ~/.config/orq/notify.toml, porque o nome do tópico funciona como senha. Rede nunca derruba a execução.
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::val::{arr, g, py, st};

const TIMEOUT: Duration = Duration::from_secs(10);
static DESKTOP: AtomicBool = AtomicBool::new(true);
static CONFIG_OVERRIDE: RwLock<Option<PathBuf>> = RwLock::new(None);

#[derive(Debug, Clone, PartialEq)]
pub struct Ntfy {
    pub server: String,
    pub topic: String,
}

/// Testes: desliga o notify-send e aponta a configuração para outro arquivo.
pub fn isolate(config: PathBuf) {
    DESKTOP.store(false, Ordering::Relaxed);
    *CONFIG_OVERRIDE.write().unwrap() = Some(config);
}

pub fn config_path() -> PathBuf {
    if let Some(path) = CONFIG_OVERRIDE.read().unwrap().clone() {
        return path;
    }
    match std::env::var_os("ORQ_NOTIFY_CONFIG").filter(|v| !v.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => crate::config::expand_user("~/.config/orq/notify.toml"),
    }
}

pub fn load(path: Option<&Path>) -> Option<Ntfy> {
    let text = std::fs::read_to_string(path.map(Path::to_path_buf).unwrap_or_else(config_path)).ok()?;
    let raw: Value = toml::from_str(&text).ok()?;
    let topic = st(&raw, "topic");
    if topic.is_empty() {
        return None;
    }
    let server = Some(st(&raw, "server")).filter(|s| !s.is_empty()).unwrap_or("https://ntfy.sh");
    Some(Ntfy { server: server.trim_end_matches('/').to_string(), topic: topic.to_string() })
}

fn random_hex(bytes: usize) -> std::io::Result<String> {
    let mut buf = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut buf)?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// Cria o arquivo com um tópico aleatório (se ainda não existe) e manda uma notificação de teste.
pub fn setup(path: Option<&Path>) -> anyhow::Result<Ntfy> {
    let p = path.map(Path::to_path_buf).unwrap_or_else(config_path);
    let cfg = match load(Some(&p)) {
        Some(cfg) => cfg,
        None => {
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&p, format!("server = \"https://ntfy.sh\"\ntopic = \"orq-{}\"\n", random_hex(16)?))?;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600))?;
            load(Some(&p)).ok_or_else(|| anyhow::anyhow!("não foi possível criar {}", p.display()))?
        }
    };
    publish(&cfg, "orq · teste", "Notificações do orq chegando neste aparelho.", 3, &[]);
    Ok(cfg)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(TIMEOUT).build()
}

pub fn publish(cfg: &Ntfy, title: &str, message: &str, priority: i64, actions: &[Value]) -> bool {
    let mut body = json!({"topic": cfg.topic, "title": title, "message": message, "priority": priority, "tags": []});
    if !actions.is_empty() {
        body["actions"] = json!(actions.iter().take(3).collect::<Vec<_>>()); // limite do ntfy
    }
    agent().post(&cfg.server).set("Content-Type", "application/json").send_string(&body.to_string()).is_ok()
}

pub fn clip(s: &str, n: usize) -> String {
    crate::val::clip(s, n)
}

pub struct AskPayload {
    pub title: String,
    pub message: String,
    pub priority: i64,
    pub actions: Vec<Value>,
}

/// Pergunta → o que publicar: só rótulos curtos (o ntfy.sh é público); botões para a recomendada e as duas
/// seguintes.
pub fn ask_payload(cfg: &Ntfy, queue: &str, ask: &Value) -> AskPayload {
    let opts = arr(ask, "options");
    let recommended = |o: &Value| g(o, "id") == g(ask, "recommended");
    let lines: Vec<String> = opts
        .iter()
        .enumerate()
        .map(|(i, o)| format!("{}) {}Opção {}", i + 1, if recommended(o) { "★ Recomendada · " } else { "" }, i + 1))
        .collect();
    let mut order: Vec<usize> = (0..opts.len()).collect();
    order.sort_by_key(|i| !recommended(&opts[*i]));
    let actions = order
        .into_iter()
        .take(3)
        .map(|i| {
            json!({"action": "http", "label": format!("{} · Opção {}", i + 1, i + 1), "method": "POST",
                   "url": format!("{}/{}-r", cfg.server, cfg.topic), "body": format!("{} {}", py(g(ask, "id")), i + 1),
                   "clear": true})
        })
        .collect();
    AskPayload {
        title: format!("orq {queue} · {} precisa de você", py(g(ask, "task"))),
        message: format!("Consulte a pergunta e os detalhes no painel antes de responder.\n{}", lines.join("\n")),
        priority: 5,
        actions,
    }
}

/// Respostas publicadas no tópico <topic>-r desde `since` (id de mensagem ou unix time). → (mensagens, novo since)
pub fn poll(cfg: &Ntfy, since: &str) -> (Vec<String>, String) {
    let url = format!("{}/{}-r/json?poll=1&since={since}", cfg.server, cfg.topic);
    let mut since = since.to_string();
    let Ok(raw) = agent().get(&url).call().map_err(|_| ()).and_then(|r| r.into_string().map_err(|_| ())) else {
        return (Vec::new(), since);
    };
    let mut msgs = Vec::new();
    for line in raw.lines() {
        let Ok(ev) = serde_json::from_str::<Value>(line) else { continue };
        if st(&ev, "event") == "message" {
            msgs.push(st(&ev, "message").to_string());
            if let Some(id) = ev.get("id").filter(|v| crate::val::truthy(v)) {
                since = py(id);
            }
        }
    }
    (msgs, since)
}

pub fn desktop(msg: &str) {
    if !DESKTOP.load(Ordering::Relaxed) {
        return;
    }
    let _ = Command::new("notify-send").args(["orq", msg]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
