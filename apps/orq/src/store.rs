//! Run dir: a única interface entre o motor e o painel.
//!
//!   events.jsonl  motor → painel: um evento por linha (fonte do journal.md e da linha do tempo)
//!   state.json    fase, ciclo e sessões de cada tarefa (o que o `resume` lê)
//!   stream.log    o stream normalizado dos harnesses, com hora
//!   <tarefa>/activity.log  o histórico da tarefa (stream e chamadas dela): ts ISO, nº de eventos, linha
//!   <tarefa>/live.jsonl  o que o agente fala, pensa e faz (coluna "Ao vivo" do painel)
//!   <tarefa>/narrator.jsonl  as mensagens do narrador; o último registro de cada id vale
//!   orq.log       o log corrido: linhas de evento + stream
//!   inbox.jsonl   painel → motor: um comando por linha
//!   engine.pid    pid do motor enquanto roda
use std::collections::HashSet;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use chrono::Local;
use serde_json::{Map, Value, json};

use crate::journal;
use crate::val::{g, num, st, truthy};

static STATE_HOME: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Testes: o registro de execuções vai para outra pasta, nunca para ~/.local/state.
pub fn isolate(state_home: PathBuf) {
    *STATE_HOME.write().unwrap() = Some(state_home);
}

/// `$XDG_STATE_HOME/orq` (padrão ~/.local/state/orq): registro das execuções e as execuções pontuais.
pub fn state_home() -> PathBuf {
    if let Some(dir) = STATE_HOME.read().unwrap().clone() {
        return dir.join("orq");
    }
    match std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir).join("orq"),
        None => crate::config::expand_user("~/.local/state/orq"),
    }
}

pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

pub fn now_iso() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    std::fs::write(&tmp, text).with_context(|| format!("gravar {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("gravar {}", path.display()))?;
    Ok(())
}

fn append_to(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().append(true).create(true).open(path)
}

/// Trava exclusiva de arquivo (flock) enquanto `f` roda.
fn locked<T>(path: &Path, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let fh = append_to(path)?;
    fh.lock()?;
    let out = f();
    let _ = fh.unlock();
    out
}

/// Linhas completas (com `\n`) de um JSONL; linha no meio da escrita ou inválida fica de fora.
pub fn read_jsonl(path: &Path) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let complete = &text[..text.rfind('\n').map_or(0, |i| i + 1)];
    complete.lines().filter(|l| !l.trim().is_empty()).filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn queue_label(queue_dir: &Path) -> String {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if name(queue_dir) == "orq" { queue_dir.parent().map(name).unwrap_or_default() } else { name(queue_dir) }
}

pub fn runs_file() -> PathBuf {
    state_home().join("runs.jsonl")
}

/// Registro das execuções, fora do repositório: `orq runs` e os comandos sem run dir leem daqui.
pub fn register_run(run_dir: &Path, queue_dir: &Path) {
    let file = runs_file();
    let rec = json!({"run": crate::config::resolve(run_dir).to_string_lossy(), "queue": queue_dir.to_string_lossy(), "ts": now_iso()});
    // conveniência: nunca derruba a execução
    let _ = file.parent().map(std::fs::create_dir_all);
    if let Ok(mut fh) = append_to(&file) {
        let _ = writeln!(fh, "{rec}");
    }
}

/// As últimas execuções, a mais recente (criada ou retomada) primeiro, sem repetição e só as que ainda existem.
pub fn registered_runs(limit: usize) -> Vec<Value> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for rec in read_jsonl(&runs_file()).into_iter().rev() {
        let run = st(&rec, "run").to_string();
        if run.is_empty() || seen.contains(&run) || !Path::new(&run).join("state.json").is_file() {
            continue;
        }
        seen.insert(run);
        out.push(rec);
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// Tempo ativo acumulado de uma tarefa, incluindo a chamada em curso.
pub fn active_seconds(task_state: &Value, at: Option<f64>) -> f64 {
    let total = num(g(task_state, "active_s")).unwrap_or(0.0);
    match num(g(task_state, "active_since")).filter(|s| *s != 0.0) {
        Some(since) => total + (at.unwrap_or_else(now) - since).max(0.0),
        None => total,
    }
}

type Stamp = (u64, u64, i64, i64);

fn stamp(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.ino(), m.size(), m.mtime(), m.mtime_nsec()))
}

fn round(x: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (x * k).round() / k
}

#[derive(Default)]
struct Inner {
    state: Value,
    state_stamp: Option<Stamp>,
    /// O state.json existe e não abre como JSON: nada é gravado por cima dele.
    state_broken: bool,
    events: Arc<Vec<Value>>,
    event_stamp: Option<Stamp>,
    event_pos: u64,
    stream_day: String,
    /// Eventos já gravados: posição das linhas do activity.log.
    n_events: Option<usize>,
    log_fh: Option<File>,
    stream_fh: Option<File>,
}

pub struct RunStore {
    pub dir: PathBuf,
    /// Headless: log também no stderr.
    pub echo: AtomicBool,
    pub events_path: PathBuf,
    pub state_path: PathBuf,
    pub stream_path: PathBuf,
    pub log_path: PathBuf,
    pub inbox_path: PathBuf,
    pub pid_path: PathBuf,
    pub journal_path: PathBuf,
    lock_path: PathBuf,
    /// O estado ou um evento não pôde ser gravado: o motor para no próximo ponto seguro (ver healthy).
    write_failed: AtomicBool,
    inner: Mutex<Inner>,
}

/// As travas do motor (execução e worktrees); soltas quando o valor sai de escopo.
pub struct EngineLock {
    _handles: Vec<File>,
}

impl RunStore {
    pub fn new(run_dir: &Path) -> RunStore {
        let dir = crate::config::resolve(run_dir);
        RunStore {
            echo: AtomicBool::new(false),
            events_path: dir.join("events.jsonl"),
            state_path: dir.join("state.json"),
            stream_path: dir.join("stream.log"),
            log_path: dir.join("orq.log"),
            inbox_path: dir.join("inbox.jsonl"),
            pid_path: dir.join("engine.pid"),
            journal_path: dir.join("journal.md"),
            lock_path: dir.join("events.lock"),
            write_failed: AtomicBool::new(false),
            inner: Mutex::new(Inner::default()),
            dir,
        }
    }

    // --- criação ---------------------------------------------------------------------------------
    pub fn create(&self, queue_dir: &Path, account: &str, register: bool) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        // streams e logs guardam saída de ferramenta (pode ter .env): só o dono lê
        std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700))?;
        if self.state_path.exists() {
            bail!("{} já tem uma execução; use orq resume", self.dir.display());
        }
        let state = json!({"queue": queue_dir.to_string_lossy(), "account": account, "tasks": {}, "inbox_offset": 0, "cost": 0.0});
        write_atomic(&self.state_path, &serde_json::to_string_pretty(&state)?)?;
        std::fs::write(&self.events_path, "")?;
        if register {
            register_run(&self.dir, queue_dir);
        }
        Ok(())
    }

    pub fn exists(&self) -> bool {
        self.state_path.is_file()
    }

    // --- log e stream -----------------------------------------------------------------------------
    pub fn log(&self, msg: &str, task: &str) {
        let line = format!("{} {msg}", Local::now().format("%Y-%m-%d %H:%M:%S"));
        if self.echo.load(Ordering::Relaxed) {
            eprintln!("{line}");
        }
        let mut inner = self.inner.lock().unwrap();
        self.write_log(&mut inner, &line);
        self.activity(&mut inner, task, msg);
    }

    pub fn stream(&self, line: &str, task: &str) {
        let at = Local::now();
        if self.echo.load(Ordering::Relaxed) {
            eprintln!("{line}");
        }
        let mut inner = self.inner.lock().unwrap();
        if inner.stream_fh.is_none() {
            inner.stream_fh = append_to(&self.stream_path).ok();
        }
        let day = at.format("%d/%m/%Y").to_string();
        let mut text = String::new();
        if day != inner.stream_day {
            // o stream só tem a hora: a data entra quando muda
            text = format!("── {day} ──\n");
            inner.stream_day = day;
        }
        text += &format!("{} {line}\n", at.format("%H:%M:%S"));
        if let Some(fh) = inner.stream_fh.as_mut() {
            let _ = fh.write_all(text.as_bytes());
        }
        self.write_log(&mut inner, &format!("{} {line}", at.format("%Y-%m-%d %H:%M:%S")));
        self.activity(&mut inner, task, line);
    }

    fn write_log(&self, inner: &mut Inner, line: &str) {
        if inner.log_fh.is_none() {
            inner.log_fh = append_to(&self.log_path).ok();
        }
        if let Some(fh) = inner.log_fh.as_mut() {
            let _ = fh.write_all(format!("{line}\n").as_bytes());
        }
    }

    /// Histórico de uma tarefa (detalhe no painel): `ts ISO<tab>eventos já gravados<tab>linha`. A contagem põe a
    /// linha entre os eventos certos mesmo quando os dois caem no mesmo segundo.
    fn activity(&self, inner: &mut Inner, task: &str, line: &str) {
        if task.is_empty() {
            return;
        }
        let n = match inner.n_events {
            Some(n) => n,
            None => {
                self.refresh_events(inner);
                let n = inner.events.len();
                inner.n_events = Some(n);
                n
            }
        };
        let dir = self.dir.join(task);
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut fh) = append_to(&dir.join("activity.log")) {
            let _ = fh.write_all(format!("{}\t{n}\t{line}\n", now_iso()).as_bytes());
        }
    }

    /// Acrescenta um registro com hora a `<tarefa>/<nome>` (live.jsonl, narrator.jsonl): o painel lê daqui, o motor não.
    pub fn append_jsonl(&self, task: &str, name: &str, mut record: Value) {
        if record.get("ts").is_none() {
            record["ts"] = json!(now_iso());
        }
        let dir = self.dir.join(task);
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut fh) = append_to(&dir.join(name)) {
            let _ = fh.write_all(format!("{record}\n").as_bytes());
        }
    }

    // --- eventos ----------------------------------------------------------------------------------
    /// Grava o evento (com `type` e `ts`) e refaz o journal e o report da tarefa. `data` é um objeto ou nulo.
    pub fn event(&self, type_: &str, data: Value) -> Value {
        let mut map = data.as_object().cloned().unwrap_or_default();
        map.insert("type".into(), json!(type_));
        map.insert("ts".into(), json!(now_iso()));
        let ev = Value::Object(map);
        if let Some(line) = journal::event_line(&ev) {
            self.log(&line, "");
        }
        let mut written = false;
        let result = locked(&self.lock_path, || {
            // motor morto no meio de um append: o evento não pode colar na linha cortada
            let cut = File::open(&self.events_path).is_ok_and(|mut fh| {
                let mut last = [0u8];
                fh.seek(SeekFrom::End(-1)).is_ok() && fh.read_exact(&mut last).is_ok() && last != *b"\n"
            });
            append_to(&self.events_path)?.write_all(format!("{}{ev}\n", if cut { "\n" } else { "" }).as_bytes())?;
            written = true;
            let evs = self.events();
            self.inner.lock().unwrap().n_events = Some(evs.len());
            // o jsonl continua intacto; o journal é derivado
            write_atomic(&self.journal_path, &journal::render(&evs))?;
            let task = st(&ev, "task");
            if !task.is_empty() && self.dir.join(task).is_dir() {
                write_atomic(&self.dir.join(task).join("report.md"), &journal::render_task(&evs, task))?;
            }
            Ok(())
        });
        if let Err(err) = result {
            if !written {
                self.write_failed.store(true, Ordering::Relaxed);
            }
            self.log(&format!("aviso: falha ao gravar o {}: {err:#}", if written { "journal" } else { "evento" }), "");
        }
        ev
    }

    pub fn notice(&self, kind: &str, text: &str, task: &str) {
        self.event("notice", json!({"task": task, "kind": kind, "text": text}));
    }

    fn refresh_events(&self, inner: &mut Inner) {
        let Some(now_stamp) = stamp(&self.events_path) else {
            inner.event_stamp = None;
            inner.event_pos = 0;
            inner.events = Arc::new(Vec::new());
            return;
        };
        if Some(now_stamp) == inner.event_stamp {
            return;
        }
        if inner.event_stamp.is_some_and(|old| old.0 != now_stamp.0 || now_stamp.1 <= old.1) {
            inner.event_pos = 0;
            inner.events = Arc::new(Vec::new());
        }
        let mut data = Vec::new();
        let read = File::open(&self.events_path).and_then(|mut fh| {
            fh.seek(SeekFrom::Start(inner.event_pos))?;
            fh.read_to_end(&mut data)
        });
        if read.is_err() {
            return;
        }
        let cut = data.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let events = Arc::make_mut(&mut inner.events);
        for line in data[..cut].split(|b| *b == b'\n') {
            if let Ok(ev) = serde_json::from_slice::<Value>(line) {
                events.push(ev);
            }
        }
        inner.event_pos += cut as u64;
        inner.event_stamp = Some(now_stamp);
    }

    /// Todos os eventos gravados. Leitura incremental: só o que chegou desde a última chamada é interpretado.
    pub fn events(&self) -> Arc<Vec<Value>> {
        let mut inner = self.inner.lock().unwrap();
        self.refresh_events(&mut inner);
        inner.events.clone()
    }

    // --- estado -----------------------------------------------------------------------------------
    fn refresh_state(&self, inner: &mut Inner) {
        let now_stamp = stamp(&self.state_path);
        if now_stamp.is_some() && now_stamp == inner.state_stamp {
            return;
        }
        let state = std::fs::read_to_string(&self.state_path).ok().and_then(|text| serde_json::from_str(&text).ok()).filter(Value::is_object);
        inner.state_broken = now_stamp.is_some() && state.is_none();
        inner.state = state.unwrap_or_else(|| json!({"tasks": {}}));
        inner.state_stamp = now_stamp;
    }

    /// Lê o estado sem copiar: `f` recebe o state.json atual.
    pub fn with_state<T>(&self, f: impl FnOnce(&Value) -> T) -> T {
        let mut inner = self.inner.lock().unwrap();
        self.refresh_state(&mut inner);
        f(&inner.state)
    }

    pub fn state(&self) -> Value {
        self.with_state(Value::clone)
    }

    /// Erro se o estado não abre ou se a gravação dele ou de um evento falhou (disco cheio, permissão): seguir seria
    /// perder a retomada e o histórico.
    pub fn healthy(&self) -> Result<()> {
        let mut inner = self.inner.lock().unwrap();
        self.refresh_state(&mut inner);
        if inner.state_broken {
            bail!("{} existe e não abre como JSON; nada foi gravado por cima. Restaure o arquivo antes de continuar", self.state_path.display());
        }
        if self.write_failed.load(Ordering::Relaxed) {
            bail!("não foi possível gravar o estado ou os eventos em {}; a execução parou para não perder dados", self.dir.display());
        }
        Ok(())
    }

    /// Altera o estado e grava (troca atômica do arquivo).
    fn mutate<T>(&self, f: impl FnOnce(&mut Map<String, Value>) -> T) -> T {
        let mut inner = self.inner.lock().unwrap();
        self.refresh_state(&mut inner);
        let out = f(inner.state.as_object_mut().unwrap());
        if inner.state_broken {
            self.write_failed.store(true, Ordering::Relaxed);
            return out;
        }
        let text = serde_json::to_string_pretty(&inner.state).unwrap_or_default();
        if let Err(err) = write_atomic(&self.state_path, &text) {
            eprintln!("orq: {err:#}");
            self.write_failed.store(true, Ordering::Relaxed);
        }
        inner.state_stamp = stamp(&self.state_path);
        out
    }

    fn task_entry<'a>(st: &'a mut Map<String, Value>, task: &str) -> &'a mut Map<String, Value> {
        let tasks = st.entry("tasks").or_insert_with(|| json!({}));
        if !tasks.is_object() {
            *tasks = json!({});
        }
        let entry = tasks.as_object_mut().unwrap().entry(task).or_insert_with(|| json!({}));
        if !entry.is_object() {
            *entry = json!({});
        }
        entry.as_object_mut().unwrap()
    }

    /// Um campo da tarefa; nulo e texto vazio contam como ausente.
    pub fn get(&self, task: &str, key: &str) -> Option<Value> {
        self.with_state(|st| st.pointer(&format!("/tasks/{}/{}", pointer(task), pointer(key))).cloned())
            .filter(|v| !v.is_null() && v.as_str() != Some(""))
    }

    pub fn get_str(&self, task: &str, key: &str) -> Option<String> {
        self.get(task, key).and_then(|v| v.as_str().map(str::to_string))
    }

    pub fn get_i64(&self, task: &str, key: &str, default: i64) -> i64 {
        self.get(task, key).and_then(|v| v.as_i64()).unwrap_or(default)
    }

    pub fn task_state(&self, task: &str) -> Value {
        self.with_state(|st| st.pointer(&format!("/tasks/{}", pointer(task))).cloned()).unwrap_or_else(|| json!({}))
    }

    pub fn set(&self, task: &str, key: &str, value: Value) {
        self.mutate(|st| Self::task_entry(st, task).insert(key.into(), value));
    }

    /// Vários campos da tarefa numa gravação só. `values` é um objeto.
    pub fn update_task(&self, task: &str, values: Value) {
        self.mutate(|st| {
            let entry = Self::task_entry(st, task);
            for (k, v) in values.as_object().into_iter().flatten() {
                entry.insert(k.clone(), v.clone());
            }
        });
    }

    pub fn top(&self, key: &str) -> Option<Value> {
        self.with_state(|st| st.get(key).cloned()).filter(|v| !v.is_null())
    }

    /// Um campo de topo que é objeto (`active_calls`, `answers`…); ausente vira `{}`.
    pub fn top_map(&self, key: &str) -> Map<String, Value> {
        self.top(key).and_then(|v| v.as_object().cloned()).unwrap_or_default()
    }

    pub fn set_top(&self, key: &str, value: Value) {
        self.mutate(|st| st.insert(key.into(), value));
    }

    // --- tempo ativo ---------------------------------------------------------------------------------
    // Parede ≠ trabalho: a espera pelo usuário e o motor parado não contam. Ativo = chamadas e verificações.
    pub fn active_start(&self, task: &str) {
        if !task.is_empty() {
            self.set(task, "active_since", json!(now()));
        }
    }

    pub fn active_stop(&self, task: &str) {
        if task.is_empty() {
            return;
        }
        self.mutate(|st| {
            let entry = Self::task_entry(st, task);
            if let Some(since) = entry.remove("active_since").as_ref().and_then(num).filter(|s| *s != 0.0) {
                let total = entry.get("active_s").and_then(num).unwrap_or(0.0) + (now() - since).max(0.0);
                entry.insert("active_s".into(), json!(round(total, 1)));
            }
        });
    }

    pub fn drop_task(&self, task: &str) {
        self.mutate(|st| st.get_mut("tasks").and_then(Value::as_object_mut).and_then(|tasks| tasks.remove(task)));
    }

    pub fn cost(&self) -> f64 {
        match self.top("cost") {
            Some(v) => num(&v).unwrap_or(0.0),
            // run do orq em bash
            None => std::fs::read_to_string(self.dir.join("cost")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0.0),
        }
    }

    /// Custo estimado por tarefa e por papel ("" = fora de tarefa, como o operador).
    pub fn cost_by(&self) -> Map<String, Value> {
        self.top_map("cost_by")
    }

    /// `usd` None: o harness não informou o custo (conta como tentativa de custo desconhecido).
    pub fn add_cost(&self, usd: Option<f64>, task: &str, role: &str) {
        let result = locked(&self.lock_path, || {
            self.mutate(|st| {
                let bump = |map: &mut Map<String, Value>, key: &str, by: f64, places: i32| {
                    let old = map.get(key).and_then(num).unwrap_or(0.0);
                    map.insert(key.into(), json!(round(old + by, places)));
                };
                let nested = |st: &mut Map<String, Value>, top: &str| -> Map<String, Value> {
                    st.get(top).and_then(|v| v.get(task)).and_then(Value::as_object).cloned().unwrap_or_default()
                };
                let store = |st: &mut Map<String, Value>, top: &str, inner: Map<String, Value>| {
                    let outer = st.entry(top).or_insert_with(|| json!({}));
                    if let Some(outer) = outer.as_object_mut() {
                        outer.insert(task.into(), Value::Object(inner));
                    }
                };
                if usd.is_none() {
                    let mut unknown = nested(st, "cost_unknown");
                    let old = unknown.get(role).and_then(Value::as_i64).unwrap_or(0);
                    unknown.insert(role.into(), json!(old + 1));
                    store(st, "cost_unknown", unknown);
                }
                let usd = usd.unwrap_or(0.0);
                bump(st, "cost", usd, 4);
                if !role.is_empty() {
                    let mut by = nested(st, "cost_by");
                    bump(&mut by, role, usd, 4);
                    store(st, "cost_by", by);
                }
            });
            Ok(())
        });
        if let Err(err) = result {
            self.write_failed.store(true, Ordering::Relaxed);
            self.log(&format!("aviso: falha ao gravar o custo: {err:#}"), "");
        }
    }

    pub fn unknown_costs(&self) -> i64 {
        self.top_map("cost_unknown")
            .values()
            .flat_map(|roles| roles.as_object().into_iter().flat_map(|o| o.values()))
            .filter_map(Value::as_i64)
            .sum()
    }

    // --- inbox ------------------------------------------------------------------------------------
    pub fn send(&self, text: &str, source: &str) -> Result<Value> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let cmd = json!({"id": format!("{nanos:x}"), "ts": now_iso(), "text": text, "source": source});
        locked(&self.inbox_path.with_extension("lock"), || {
            append_to(&self.inbox_path)?.write_all(format!("{cmd}\n").as_bytes())?;
            Ok(())
        })?;
        Ok(cmd)
    }

    /// Comandos pendentes; ler não confirma entrega.
    pub fn take_inbox(&self) -> Vec<Value> {
        let offset = self.top("inbox_offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        read_jsonl(&self.inbox_path).into_iter().skip(offset).collect()
    }

    pub fn ack_inbox(&self, cmd: &Value) {
        if self.take_inbox().first().is_some_and(|first| g(first, "id") == g(cmd, "id")) {
            let offset = self.top("inbox_offset").and_then(|v| v.as_u64()).unwrap_or(0);
            self.set_top("inbox_offset", json!(offset + 1));
        }
    }

    // --- processo ---------------------------------------------------------------------------------
    /// Um motor por execução e por worktree: trava `engine.lock` no run dir e `orq.lock` no .git de cada repo.
    pub fn engine_lock(&self, repos: &[PathBuf]) -> Result<EngineLock> {
        let mut paths = vec![self.dir.join("engine.lock")];
        let mut git_dirs: Vec<PathBuf> = Vec::new();
        for repo in repos {
            let out = Command::new("git").arg("-C").arg(repo).args(["rev-parse", "--absolute-git-dir"]).output()?;
            if !out.status.success() {
                bail!("{} não é um repositório git", repo.display());
            }
            git_dirs.push(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()));
        }
        git_dirs.sort();
        git_dirs.dedup();
        paths.extend(git_dirs.iter().map(|d| d.join("orq.lock")));
        let mut handles = Vec::new();
        for path in paths {
            let fh = append_to(&path)?;
            // engine_alive() testa a trava por um instante (o painel, a cada 500 ms): tolera essa colisão
            for attempt in 0..20 {
                match fh.try_lock() {
                    Ok(()) => break,
                    Err(TryLockError::WouldBlock) if attempt < 19 => std::thread::sleep(Duration::from_millis(50)),
                    Err(TryLockError::WouldBlock) => bail!("já há um motor rodando nesta execução ou árvore de trabalho"),
                    Err(TryLockError::Error(err)) => return Err(err.into()),
                }
            }
            handles.push(fh);
        }
        Ok(EngineLock { _handles: handles })
    }

    pub fn engine_alive(&self) -> bool {
        let lock = self.dir.join("engine.lock");
        if lock.exists() {
            let Ok(fh) = append_to(&lock) else { return false };
            return match fh.try_lock() {
                Ok(()) => {
                    let _ = fh.unlock();
                    false
                }
                Err(TryLockError::WouldBlock) => true,
                Err(TryLockError::Error(_)) => false,
            };
        }
        // execução anterior à trava: vale o pid
        std::fs::read_to_string(&self.pid_path)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
            .is_some_and(|pid| Path::new(&format!("/proc/{pid}")).exists())
    }

    /// O que a execução ainda tem em aberto para o usuário, se houver.
    pub fn open_ask(&self) -> Option<Value> {
        self.top("open_ask").filter(truthy)
    }
}

/// Escapa um segmento de JSON Pointer.
fn pointer(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}
