//! orq — fila de tarefas para agentes de código. Documentação: ~/.ai-setup/docs/orq.md
use std::collections::HashMap;
use std::io::{IsTerminal, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use chrono::Local;
use serde_json::{Value, json};

use crate::config::{self, Config, Flags, stem, task_files};
use crate::engine::{self, Engine, Task};
use crate::harness::process::{kill_all, kill_orphans};
use crate::store::{RunStore, queue_label, register_run, registered_runs};
use crate::val::{arr, g, st, truthy};
use crate::{council, journal, notify, wizard};

pub const USAGE: &str = "\
Uso:
  orq \"<demanda>\" [--file demanda.md] [--no-refine] [--repo DIR] [--account N] [--headless]
                                 uma demanda só, assistida: refina com você, você aprova o plano, e ela passa por
                                 plano → execução → verificação → revisão (a fila é N vezes esse mesmo processo)
  orq new <pasta> [--repo DIR]   cria <pasta>/orq/ e abre o wizard (sessão interativa com a skill orq-setup)
  orq check <pasta>              confere a fila antes de rodar
  orq run <pasta> [--repo DIR] [--account N] [--run-dir DIR] [--next N] [--new] [--headless]
  orq runs [-n 10]               as últimas execuções: estado, tarefas feitas/total, fila e run dir
  orq resume [run-dir] [--account N] [--retry NN-tarefa]... [--next N] [--headless]
  orq attach [run-dir]           reabre o painel (q desanexa; a execução continua)
  orq status [run-dir]           tarefas, custo e a pergunta aberta, com o comando que a responde
  orq review [run-dir]           o que conferir em cada tarefa: commits, como validar, pendências, diff
  orq send [run-dir] \"/add …\" | \"/skip NN\" | \"/note …\" | \"/decision qid opção\" | \"/narrate NN\" | \"/pause\" | \"/resume\" | \"/stop\"
  orq decide \"<pergunta>\" --option id=\"rótulo: detalhe\" --option id=\"…\" [--context \"…\"] [--repo DIR]
  orq notify setup | test         ntfy no celular: cria o tópico (~/.config/orq/notify.toml) / manda um teste
  orq selftest

Sem --headless (e num terminal), o motor roda em segundo plano e o painel abre no terminal.
--next N executa só as próximas N tarefas e para; orq resume continua (com ou sem --next).
orq run de uma fila cuja última execução não terminou continua essa execução; --new (ou --run-dir) começa do zero.
Sem run dir, attach/status/send usam a execução mais recente que está rodando (ou a última); resume e review, a última.
<pasta>: a pasta da atividade (com orq/ dentro) ou a própria fila (NN-nome.md + orq.toml ou queue.conf).
";

/// Argumentos de um subcomando: posicionais, flags com valor (repetíveis) e flags sem valor.
#[derive(Debug, Default)]
pub struct Args {
    pub pos: Vec<String>,
    values: HashMap<String, Vec<String>>,
    switches: Vec<String>,
}

impl Args {
    pub fn parse(argv: &[String], with_value: &[&str], switches: &[&str]) -> Result<Args> {
        let mut args = Args::default();
        let mut it = argv.iter();
        while let Some(arg) = it.next() {
            let Some(flag) = arg.strip_prefix("--").filter(|f| !f.is_empty()).or_else(|| arg.strip_prefix('-').filter(|f| f.len() == 1 && !f.starts_with(char::is_numeric))) else {
                args.pos.push(arg.clone());
                continue;
            };
            let (name, inline) = match flag.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (flag, None),
            };
            if switches.contains(&name) && inline.is_none() {
                args.switches.push(name.to_string());
            } else if with_value.contains(&name) {
                let value = inline.or_else(|| it.next().cloned()).ok_or_else(|| anyhow!("--{name} pede um valor"))?;
                args.values.entry(name.to_string()).or_default().push(value);
            } else {
                bail!("opção desconhecida: {arg}");
            }
        }
        Ok(args)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).and_then(|v| v.last()).map(String::as_str)
    }

    pub fn all(&self, name: &str) -> Vec<String> {
        self.values.get(name).cloned().unwrap_or_default()
    }

    pub fn on(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }

    /// `--next N`, a partir de 1.
    fn next(&self) -> Result<Option<usize>> {
        self.value("next").map(|v| v.parse().ok().filter(|n| *n >= 1).ok_or_else(|| anyhow!("--next exige um número a partir de 1"))).transpose()
    }

    fn flags(&self) -> Flags {
        Flags { account: self.value("account").map(str::to_string), repo: self.value("repo").map(str::to_string) }
    }
}

fn load_run_cfg(store: &RunStore, args: &Args) -> Result<Config> {
    store.healthy()?;
    let queue = PathBuf::from(store.top("queue").and_then(|v| v.as_str().map(str::to_string)).ok_or_else(|| anyhow!("{} não é um run dir", store.dir.display()))?);
    if let Some(mut raw) = store.top("config").filter(truthy) {
        if let Some(account) = args.value("account") {
            raw = config::deep_merge(&raw, &json!({"accounts": {"claude": {"default": account}}}));
        }
        return config::from_raw(raw, &queue);
    }
    // Runs anteriores ao snapshot: ao menos preserve o repo registrado no início.
    let events = store.events();
    let repo = events.iter().find(|e| st(e, "type") == "run_start").map(|e| st(e, "repo").to_string()).filter(|r| !r.is_empty());
    let account = args.value("account").map(str::to_string).or_else(|| store.top("account").map(|v| crate::val::py(&v)));
    config::load(Some(&queue), &Flags { repo, account }, None)
}

/// O motor em primeiro plano: roda a fila até o fim ou até um sinal.
pub fn run_engine(cfg: Config, store: Rc<RunStore>, retries: &[String], resumed: bool, next: Option<usize>) -> Result<i32> {
    let _lock = store.engine_lock(&cfg.repos())?;
    let known: Vec<String> = task_files(&cfg.queue_dir).iter().map(|p| stem(p)).collect();
    if retries.iter().any(|tid| !known.contains(tid)) {
        bail!("--retry exige o nome exato de uma tarefa existente");
    }
    if !retries.is_empty() && cfg.get(&["run", "mode"]).and_then(Value::as_str) == Some("assisted") {
        store.set_top("plan_ahead", Value::Null); // o plano novo também espera a aprovação do dono
    }
    let mut seen: Vec<&String> = Vec::new();
    for tid in retries {
        if seen.contains(&tid) {
            continue;
        }
        seen.push(tid);
        let dir = store.dir.join(tid);
        let archive = format!("{tid}.tentativa-{}", Local::now().format("%Y%m%d%H%M%S%6f"));
        if dir.exists() {
            std::fs::rename(&dir, store.dir.join(&archive))?;
        }
        store.drop_task(tid);
        if store.top("open_ask").is_some_and(|ask| st(&ask, "task") == tid) {
            store.set_top("open_ask", Value::Null);
        }
        let mut calls = store.top_map("active_calls");
        calls.retain(|k, _| !k.starts_with(&format!("{tid}:")));
        store.set_top("active_calls", Value::Object(calls));
        store.event("notice", json!({"kind": "retry", "task": tid, "archive": archive, "text": format!("Tarefa {tid} recomeça do zero (orq resume --retry).")}));
    }
    store.set_top("config", cfg.raw.clone());
    if resumed {
        if let Some(queue) = store.top("queue").and_then(|v| v.as_str().map(PathBuf::from)) {
            register_run(&store.dir, &queue); // sobe na lista do orq runs
        }
        store.set_top("control", json!({"paused": false, "stop": false}));
        store.event("run_resume", json!({}));
    }
    std::fs::write(&store.pid_path, std::process::id().to_string())?;
    let children = store.dir.join("children");
    std::fs::create_dir_all(&children)?;
    let orphans = kill_orphans(&children);
    if orphans != 0 {
        store.notice("orphans", &format!("{orphans} processo(s) de harness de um motor anterior ainda rodavam e foram encerrados: confira `git status` no repositório."), "");
    }
    let result = engine::block_on(async {
        use tokio::signal::unix::{SignalKind, signal};
        let eng = Engine::new(cfg, store.clone())?;
        *eng.children_dir.borrow_mut() = Some(children);
        eng.budget.set(next);
        // SIGHUP: terminal fechado com o motor em primeiro plano
        let mut signals = [SignalKind::interrupt(), SignalKind::terminate(), SignalKind::hangup()].map(signal);
        let interrupted = async {
            let waits = signals.iter_mut().filter_map(|s| s.as_mut().ok()).map(|s| Box::pin(s.recv()));
            futures_util::future::select_all(waits).await;
        };
        tokio::select! {
            done = eng.run() => Ok(if done? { 0 } else { 1 }),
            _ = interrupted => {
                kill_all();
                store.notice("interrupted", &format!("Execução interrompida (sinal). Continue com: orq resume {}", store.dir.display()), "");
                Ok(130)
            }
        }
    });
    crate::harness::process::settle();
    let _ = std::fs::remove_file(&store.pid_path);
    result
}

/// Headless: o motor em primeiro plano. Senão: motor desanexado + painel.
fn start(store: Rc<RunStore>, cfg: Config, args: &Args, resumed: bool) -> Result<i32> {
    if args.on("headless") || !std::io::stdout().is_terminal() {
        store.echo.store(true, std::sync::atomic::Ordering::Relaxed);
        return run_engine(cfg, store, &args.all("retry"), resumed, args.next()?);
    }
    let out_path = store.dir.join("engine.out");
    let out = std::fs::OpenOptions::new().create(true).append(true).open(&out_path)?;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("_engine").arg(&store.dir);
    for key in ["account", "repo", "next"] {
        if let Some(value) = args.value(key) {
            cmd.args([format!("--{key}"), value.to_string()]);
        }
    }
    for tid in args.all("retry") {
        cmd.args(["--retry", &tid]);
    }
    if resumed {
        cmd.arg("--resumed");
    }
    cmd.stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out).process_group(0);
    // SAFETY: setsid é async-signal-safe; desanexa o motor do terminal.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn()?;
    let mut alive = false;
    for _ in 0..50 {
        alive = store.engine_alive();
        if alive {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if !alive {
        let ended = store.events().iter().any(|e| st(e, "type") == "run_end" || (st(e, "type") == "notice" && matches!(st(e, "kind"), "stopped" | "interrupted")));
        if !ended {
            // morreu ao subir (configuração, regras…): o erro está no engine.out, não no painel
            let tail = engine::tail_lines(&out_path, 8);
            bail!("o motor não subiu{}", if tail.is_empty() { format!(" (ver {})", out_path.display()) } else { format!(":\n  {}", tail.join("\n  ")) });
        }
    }
    attach(&store)
}

fn attach(store: &RunStore) -> Result<i32> {
    if !(std::io::stdout().is_terminal() && std::io::stdin().is_terminal()) {
        print_status(store); // sem terminal não há painel: o estado em texto
        return Ok(0);
    }
    let config = store.top("config").unwrap_or_default();
    let motion = g(g(&config, "ui"), "motion").as_bool().unwrap_or(true) && std::env::var_os("NO_MOTION").is_none();
    let mouse = g(g(&config, "ui"), "mouse").as_bool().unwrap_or(true);
    crate::tui::app::run(&store.dir, motion, mouse)?;
    if store.engine_alive() {
        println!("Painel fechado; o motor segue em segundo plano. Reabra com: orq attach {}", store.dir.display());
    } else {
        println!("Motor parado. journal: {}", store.journal_path.display());
    }
    Ok(0)
}

/// O run dir informado ou, sem ele, o mais recente do registro (o que estiver rodando, se preferido).
fn pick_run(arg: Option<&str>, prefer_alive: bool) -> Result<Rc<RunStore>> {
    if let Some(arg) = arg {
        let store = RunStore::new(Path::new(arg));
        if !store.exists() {
            bail!("não é um run dir: {arg}");
        }
        return Ok(Rc::new(store));
    }
    let runs = registered_runs(usize::MAX);
    let alive = runs.iter().find(|r| prefer_alive && RunStore::new(Path::new(st(r, "run"))).engine_alive());
    let Some(chosen) = alive.or(runs.first()) else {
        bail!("nenhuma execução registrada: informe o run dir (orq runs lista as conhecidas)");
    };
    eprintln!("orq: {}", st(chosen, "run"));
    Ok(Rc::new(RunStore::new(Path::new(st(chosen, "run")))))
}

pub fn run_state(store: &RunStore) -> &'static str {
    if store.engine_alive() {
        return if store.top("open_ask").is_some_and(|a| truthy(&a)) { "esperando você" } else { "rodando" };
    }
    if journal::current_events(&store.events()).iter().any(|e| st(e, "type") == "run_end") {
        return "terminou";
    }
    "parada" // interrompida ou /stop: orq resume continua
}

/// A fila de uma execução do registro.
fn queue_of(store: &RunStore, record: &Value) -> PathBuf {
    PathBuf::from(store.top("queue").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| st(record, "queue").to_string()))
}

fn done_count(store: &RunStore) -> usize {
    g(&store.state(), "tasks").as_object().map_or(0, |tasks| tasks.values().filter(|t| truthy(g(t, "result"))).count())
}

fn cmd_runs(args: &Args) -> Result<i32> {
    let limit = args.value("n").or(args.value("limit")).map_or(Ok(10), str::parse::<usize>).map_err(|_| anyhow!("-n pede um número"))?;
    let runs = registered_runs(limit);
    if runs.is_empty() {
        println!("nenhuma execução registrada");
        return Ok(0);
    }
    println!("{:<15} {:>6}  {:<28} run dir", "estado", "feitas", "fila");
    for r in &runs {
        let store = RunStore::new(Path::new(st(r, "run")));
        let (queue, done) = (queue_of(&store, r), done_count(&store));
        let label: String = queue_label(&queue).chars().take(28).collect();
        println!("{:<15} {:>6}  {label:<28} {}", run_state(&store), format!("{done}/{}", task_files(&queue).len()), st(r, "run"));
    }
    Ok(0)
}

fn cmd_run(args: &Args) -> Result<i32> {
    let Some(queue) = args.pos.first().map(PathBuf::from).filter(|q| q.is_dir()) else { bail!("informe a pasta da fila") };
    args.next()?; // recusa antes de criar o run dir
    run_queue(&queue, args)
}

/// As linhas com texto da seção `## Verificar` da demanda.
fn verify_section(task_text: &str) -> impl Iterator<Item = &str> {
    task_text.lines().skip_while(|l| l.trim() != "## Verificar").skip(1).map(str::trim).filter(|l| !l.is_empty())
}

/// O comando da seção `## Verificar` da demanda refinada: uma linha inteira entre crases ou a primeira linha de um
/// bloco de código. Qualquer outro texto não vira shell; o molde sem preencher (`<comando>`) conta como ausente.
pub fn verify_of(task_text: &str) -> Option<String> {
    let mut lines = verify_section(task_text);
    let first = lines.next()?;
    let command = if first.starts_with("```") {
        lines.next().filter(|l| !l.starts_with("```"))?
    } else {
        first.strip_prefix('`')?.strip_suffix('`').filter(|c| !c.contains('`'))?.trim()
    };
    (!command.is_empty() && !command.starts_with('<') && !command.starts_with('#')).then(|| command.to_string())
}

/// `orq "texto"`: uma demanda pelo processo inteiro, assistida. Refina com o dono (sessão interativa), grava a
/// tarefa numa fila de 1 em `~/.local/state/orq/do/` e roda com `mode = "assisted"` (o plano espera a aprovação).
fn cmd_do(args: &Args) -> Result<i32> {
    let demand = match args.value("file") {
        Some(file) => std::fs::read_to_string(file).with_context(|| format!("não consegui ler {file}"))?,
        None => args.pos.join(" "),
    };
    if demand.trim().is_empty() {
        bail!("a demanda está vazia");
    }
    let repo = match args.value("repo") {
        Some(repo) => config::resolve(Path::new(repo)),
        None => config::git_toplevel(&std::env::current_dir()?).ok_or_else(|| anyhow!("esta pasta não é um repositório git: rode de dentro do projeto ou passe --repo DIR"))?,
    };
    let name = crate::control::slug(&demand, 4);
    let activity = crate::store::state_home().join("do").join(format!("{}-{name}", Local::now().format("%Y-%m-%d-%H%M%S")));
    let queue = activity.join("orq");
    std::fs::create_dir_all(&queue)?;
    let task_file = queue.join(format!("01-{name}.md"));
    std::fs::write(&task_file, format!("{}\n", demand.trim_end()))?;
    let toml_text = |text: &str| toml::Value::String(text.to_string()).to_string();
    let mut settings = format!("[run]\nrepo = {}\nmode = \"assisted\"\n", toml_text(&repo.to_string_lossy()));
    std::fs::write(queue.join("orq.toml"), &settings)?;
    let cfg = config::load(Some(&queue), &args.flags(), None)?;
    if !args.on("no-refine") && std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        println!("orq: refinando a demanda com {} (sessão interativa). Ao sair dela, a execução começa.\n     tarefa: {}\n", cfg.roles["wizard"].label(), task_file.display());
        let text = engine::prompt("refine", &[("REPO", repo.display().to_string()), ("TASK_FILE", task_file.display().to_string()), ("DEMAND", demand.trim().to_string())])?;
        let code = wizard::interactive(&cfg, "wizard", &text, &repo)?;
        if code != 0 {
            bail!("a sessão de refinamento saiu com erro ({code}). A demanda ficou em {}: rode orq --file <esse arquivo> --no-refine para seguir sem refinar", task_file.display());
        }
    }
    let text = std::fs::read_to_string(&task_file)?;
    if text.trim().is_empty() {
        bail!("a tarefa ficou vazia: {}", task_file.display());
    }
    if let Some(command) = verify_of(&text) {
        settings += &format!("\n[verify]\ncommand = {}\n", toml_text(&command));
        std::fs::write(queue.join("orq.toml"), &settings)?;
        println!("orq: verificação automática: `{command}`");
    } else if verify_section(&text).next().is_some_and(|l| !l.starts_with('#') && !l.starts_with("`<")) {
        println!("orq: a seção \"## Verificar\" não traz um comando entre crases nem num bloco de código: segue sem verificação automática.");
    }
    if !text.contains("## Pronto quando") {
        println!("orq: a tarefa não tem a seção \"## Pronto quando\": o revisor vai julgar sem critérios de aceite escritos.");
    }
    println!("orq: {}", task_file.display());
    run_queue(&queue, args)
}

fn run_queue(queue: &Path, args: &Args) -> Result<i32> {
    let queue_dir = config::resolve_queue_dir(queue);
    let cfg = config::load(Some(&queue_dir), &args.flags(), None)?;
    cfg.rules_text()?; // falha aqui, antes de criar o run dir
    for task in cfg.task_ids() {
        cfg.task_config(&task).rules_text()?;
    }
    if !args.on("new") && args.value("run-dir").is_none() {
        if let Some(prev) = last_run_of(&queue_dir).filter(|prev| run_state(prev) != "terminou") {
            if prev.engine_alive() {
                bail!("esta fila já está rodando; use orq attach {}", prev.dir.display());
            }
            eprintln!("orq: continuando {} ({} tarefa(s) feita(s)); --new começa do zero", prev.dir.display(), done_count(&prev));
            let cfg = load_run_cfg(&prev, args)?;
            return start(prev, cfg, args, true);
        }
    }
    // segundos no nome: duas execuções no mesmo minuto não disputam a pasta
    let run_dir = args.value("run-dir").map_or_else(|| queue_dir.join("runs").join(Local::now().format("%Y-%m-%d-%H%M%S").to_string()), PathBuf::from);
    let store = Rc::new(RunStore::new(&run_dir));
    store.create(&queue_dir, &cfg.get(&["accounts", "claude", "default"]).map(crate::val::py).unwrap_or_default(), true)?;
    Engine::new(cfg.clone(), store.clone())?.start_event();
    store.log(&format!("run dir: {}", store.dir.display()), "");
    start(store, cfg, args, false)
}

/// A execução mais recente (criada ou retomada) desta fila, pelo registro.
fn last_run_of(queue_dir: &Path) -> Option<Rc<RunStore>> {
    let queue_dir = config::resolve(queue_dir);
    registered_runs(usize::MAX).iter().find_map(|r| {
        let store = RunStore::new(Path::new(st(r, "run")));
        (config::resolve(&queue_of(&store, r)) == queue_dir).then(|| Rc::new(store))
    })
}

fn cmd_resume(args: &Args) -> Result<i32> {
    args.next()?;
    let store = pick_run(args.pos.first().map(String::as_str), false)?;
    if store.engine_alive() {
        bail!("o motor desta execução ainda está rodando; use orq attach {}", store.dir.display());
    }
    let cfg = load_run_cfg(&store, args)?;
    start(store, cfg, args, true)
}

pub fn task_status_rows(store: &RunStore, queue_dir: &Path) -> Vec<(String, String, String)> {
    let state = store.state();
    task_files(queue_dir)
        .iter()
        .map(|f| {
            let id = stem(f);
            let t = g(g(&state, "tasks"), &id);
            let result = match (st(t, "result"), st(t, "phase")) {
                ("", "") => "pendente".to_string(),
                ("", phase) => format!("em andamento: {phase}"),
                (result, _) => result.to_string(),
            };
            let cycle = g(t, "cycle").as_i64().filter(|c| *c != 0).map_or(String::new(), |c| format!("ciclo {c}"));
            (id, result, cycle)
        })
        .collect()
}

fn print_status(store: &RunStore) {
    let queue = store.top("queue").and_then(|v| v.as_str().map(PathBuf::from)).unwrap_or_default();
    let rows = task_status_rows(store, &queue);
    let width = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
    for (id, result, cycle) in &rows {
        println!("{id:<width$}  {result:<28}  {cycle}");
    }
    println!(
        "motor: {} · custo US$ {:.2}{}",
        if store.engine_alive() { "rodando" } else { "parado" },
        store.cost(),
        if store.unknown_costs() != 0 { " (parcial: há tentativas com custo não informado)" } else { "" }
    );
    println!("journal: {}", store.journal_path.display());
    let Some(ask) = store.top("open_ask").filter(truthy) else { return };
    println!("\nPERGUNTA ABERTA ({}): {}", st(&ask, "task"), st(&ask, "question"));
    if !st(&ask, "diagnosis").is_empty() {
        println!("  {}", st(&ask, "diagnosis"));
    }
    let options = arr(&ask, "options");
    let recommended = st(&ask, "recommended");
    for (i, o) in options.iter().enumerate() {
        println!("  {}. {}{}", i + 1, st(o, "label"), if st(o, "id") == recommended { " (recomendada)" } else { "" });
    }
    let rec = options.iter().position(|o| st(o, "id") == recommended).map_or(1, |i| i + 1);
    println!("responda (troque o número se quiser outra opção): orq send {} \"/answer {} {rec}\"", store.dir.display(), st(&ask, "id"));
}

fn cmd_send(args: &Args) -> Result<i32> {
    let (run_dir, text) = match args.pos.as_slice() {
        [text] => (None, text),
        [run_dir, text] => (Some(run_dir.as_str()), text),
        _ => bail!("uso: orq send [run-dir] \"/comando …\" (o comando entre aspas)"),
    };
    let store = pick_run(run_dir, true)?;
    let cmd = store.send(text, "orq send")?;
    if !store.engine_alive() {
        println!("motor parado: o comando fica na caixa de entrada e vale no próximo orq resume");
        return Ok(0);
    }
    for _ in 0..50 {
        if let Some(ack) = store.events().iter().find(|e| st(e, "type") == "control_ack" && st(e, "id") == st(&cmd, "id")) {
            let ok = truthy(g(ack, "ok"));
            println!("{}{}", if ok { "ok: " } else { "recusado: " }, st(ack, "result"));
            return Ok(if ok { 0 } else { 1 });
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("enviado; o motor ainda não respondeu (ver a timeline)");
    Ok(0)
}

fn cmd_decide(args: &Args) -> Result<i32> {
    let options = args.all("option");
    let (Some(question), true) = (args.pos.first(), options.len() >= 2) else {
        bail!("uso: orq decide \"<pergunta>\" --option a=\"…\" --option b=\"…\"");
    };
    let cwd = std::env::current_dir()?;
    let cfg = config::load(Some(&cwd), &args.flags(), None)?;
    let run_dir = std::env::temp_dir().join(format!("orq-decide-{}", &engine::new_uuid()[..8]));
    std::fs::create_dir(&run_dir)?; // em /tmp: falha se alguém já criou a pasta
    let store = Rc::new(RunStore::new(&run_dir));
    store.create(&cwd, &cfg.get(&["accounts", "claude", "default"]).map(crate::val::py).unwrap_or_default(), false)?;
    let options: Vec<Value> = options
        .iter()
        .map(|o| {
            let (id, rest) = o.split_once('=').unwrap_or((o, ""));
            json!({"id": id, "label": rest.split(':').next().unwrap_or(""), "detail": rest})
        })
        .collect();
    let q = json!({"id": "decide", "question": question, "context": args.value("context").unwrap_or("(sem contexto)"), "options": options});
    let dir = store.dir.join("decide");
    std::fs::create_dir_all(&dir)?;
    let t = Task {
        cfg: cfg.clone(), id: "decide".into(), file: dir.clone(), text: "(decisão avulsa)".into(), plan_file: PathBuf::from("(nenhum)"),
        decisions_file: dir.join("decisions.md"), dir, base_prompt: String::new(),
    };
    let (voter, tiebreak) = (&cfg.roles["voter"], &cfg.roles["tiebreak"]);
    store.event("run_start", json!({
        "queue": "decide", "repo": cfg.repo().to_string_lossy(), "account": voter.account, "planner": "-", "executor": "-",
        "voter": voter.label(), "tiebreak": tiebreak.label(), "voters": cfg.voters(), "max_cycles": 0}));
    let answer = engine::block_on(async {
        let eng = Engine::new(cfg.clone(), store.clone())?;
        match council::decide(&eng, &t, "linha de comando", &q).await {
            Ok(answer) => Ok(answer),
            Err(engine::Flow::Fatal(err)) => Err(err),
            Err(_) => Ok(None),
        }
    })?;
    println!("{}", answer.as_deref().unwrap_or("o conselho não decidiu"));
    eprintln!("detalhes: {}", store.journal_path.display());
    Ok(if answer.is_some() { 0 } else { 1 })
}

fn cmd_notify(args: &Args) -> Result<i32> {
    match args.pos.first().map(String::as_str) {
        Some("setup") => {
            let cfg = notify::setup(None)?;
            println!(
                "tópico: {} (servidor {})\nNo app ntfy: + Subscribe to topic → cole o tópico (no Android, ligue Instant delivery).\n\
                 Configuração em {}. Uma notificação de teste foi enviada.",
                cfg.topic, cfg.server, notify::config_path().display()
            );
            Ok(0)
        }
        Some("test") => {
            let Some(cfg) = notify::load(None) else { bail!("sem {}: rode `orq notify setup`", notify::config_path().display()) };
            let ok = notify::publish(&cfg, "orq · teste", "Notificação de teste do orq.", 3, &[]);
            println!("{}", if ok { "enviada" } else { "falhou (confira a rede)" });
            Ok(if ok { 0 } else { 1 })
        }
        _ => bail!("uso: orq notify setup | test"),
    }
}

/// Hook PreToolUse do claude nas chamadas do orq: nega subagent em background. O `claude -p` termina quando o
/// modelo devolve a saída e mata o que ficou em background, e o trabalho do subagent se perde. Bash em background
/// segue liberado (testes e `make dev`, que o modelo espera).
fn hook_no_background_agent() -> i32 {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let background = serde_json::from_str::<Value>(&input).ok().is_some_and(|v| truthy(g(g(&v, "tool_input"), "run_in_background")));
    if background {
        eprintln!(
            "Nesta fila a sessão termina quando você devolve a saída, e o que estiver em background é morto. Rode o subagent em \
             primeiro plano (run_in_background=false) ou faça você mesmo."
        );
        return 2;
    }
    0
}

fn cmd_selftest() -> Result<i32> {
    // a suíte mora com a fonte de onde este binário foi compilado
    Ok(Command::new("cargo").arg("test").current_dir(env!("CARGO_MANIFEST_DIR")).status()?.code().unwrap_or(1))
}

fn dispatch(cmd: &str, rest: &[String]) -> Result<i32> {
    match cmd {
        "run" => cmd_run(&Args::parse(rest, &["repo", "account", "run-dir", "next"], &["headless", "new"])?),
        "runs" => cmd_runs(&Args::parse(rest, &["n", "limit"], &[])?),
        "resume" => cmd_resume(&Args::parse(rest, &["account", "retry", "next"], &["headless"])?),
        "attach" => attach(&*pick_run(Args::parse(rest, &[], &[])?.pos.first().map(String::as_str), true)?),
        "_engine" => {
            // Interno: o motor desanexado que o `orq run` sobe.
            let args = Args::parse(rest, &["account", "repo", "retry", "next"], &["resumed"])?;
            let store = Rc::new(RunStore::new(Path::new(args.pos.first().ok_or_else(|| anyhow!("_engine pede o run dir"))?)));
            let cfg = load_run_cfg(&store, &args)?;
            run_engine(cfg, store, &args.all("retry"), args.on("resumed"), args.next()?)
        }
        "_hook" if rest.first().map(String::as_str) == Some("no-background-agent") => Ok(hook_no_background_agent()),
        "status" => {
            print_status(&*pick_run(Args::parse(rest, &[], &[])?.pos.first().map(String::as_str), true)?);
            Ok(0)
        }
        "review" => {
            let store = pick_run(Args::parse(rest, &[], &[])?.pos.first().map(String::as_str), false)?;
            print!("{}", journal::render_review(&store.events()));
            println!("journal: {}", store.journal_path.display());
            Ok(0)
        }
        "send" => cmd_send(&Args { pos: rest.to_vec(), ..Default::default() }),
        "decide" => cmd_decide(&Args::parse(rest, &["option", "context", "repo", "account"], &[])?),
        "new" => {
            let args = Args::parse(rest, &["repo"], &[])?;
            wizard::new(Path::new(args.pos.first().ok_or_else(|| anyhow!("uso: orq new <pasta> [--repo DIR]"))?), args.value("repo"))
        }
        "check" => {
            let args = Args::parse(rest, &[], &[])?;
            let path = PathBuf::from(args.pos.first().ok_or_else(|| anyhow!("uso: orq check <pasta>"))?);
            if !path.is_dir() {
                bail!("pasta não existe: {}", path.display());
            }
            Ok(wizard::check(&path))
        }
        "notify" => cmd_notify(&Args::parse(rest, &[], &[])?),
        "selftest" => cmd_selftest(),
        _ => {
            // Não é subcomando: uma frase entre aspas (ou --file) é a demanda do `orq "texto"`.
            let all: Vec<String> = std::iter::once(cmd.to_string()).chain(rest.iter().cloned()).collect();
            match Args::parse(&all, &["file", "repo", "account", "run-dir"], &["no-refine", "headless"]) {
                Ok(args) if args.value("file").is_some() || args.pos.iter().any(|p| p.trim().contains(char::is_whitespace)) => cmd_do(&args),
                _ => {
                    print!("{USAGE}");
                    if !cmd.starts_with('-') && cmd != "help" {
                        eprintln!("\norq: comando desconhecido: {cmd} (para rodar uma demanda, escreva a frase entre aspas)");
                    }
                    Ok(1)
                }
            }
        }
    }
}

pub fn main(argv: &[String]) -> i32 {
    let Some(cmd) = argv.first() else {
        print!("{USAGE}");
        return 0;
    };
    match dispatch(cmd, &argv[1..]) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("orq: {err:#}");
            1
        }
    }
}
