//! O processo de um harness: sessão própria (grupo de processos), stream cru em disco, timeout e encerramento
//! do grupo inteiro em qualquer saída (fim normal, timeout, cancelamento, queda do motor).
use std::collections::HashSet;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::time::Instant;

/// Tolerância para o que sobrou do grupo depois de o processo principal sair.
const DRAIN: Duration = Duration::from_secs(2);

static ACTIVE: Mutex<Option<HashSet<i32>>> = Mutex::new(None);

static PENDING_KILLS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

/// Espera os KILL agendados por chamadas canceladas: o motor não sai deixando vivo quem ignorou o TERM.
pub fn settle() {
    let pending: Vec<_> = PENDING_KILLS.lock().unwrap().drain(..).collect();
    for kill in pending {
        let _ = kill.join();
    }
}

fn killpg(pgid: i32, signal: i32) {
    // SAFETY: killpg não toca memória; grupo inexistente devolve ESRCH, ignorado.
    unsafe {
        libc::killpg(pgid, signal);
    }
}

/// TERM e, um segundo depois, KILL, para quem ignora o TERM (ver settle).
fn terminate(pgid: i32) {
    killpg(pgid, libc::SIGTERM);
    PENDING_KILLS.lock().unwrap().push(std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        killpg(pgid, libc::SIGKILL);
    }));
}

/// Grupos de processos que um motor anterior deixou vivos (kill -9, OOM): encerra e apaga o marcador.
/// O nome do marcador é o pgid, que o sistema não reaproveita enquanto o grupo tiver algum processo. → quantos.
pub fn kill_orphans(dir: &Path) -> usize {
    let mut n = 0;
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if let Ok(pgid) = entry.file_name().to_string_lossy().parse::<i32>() {
            // SAFETY: como em killpg(); aqui o retorno diz se o grupo existia.
            if pgid > 1 && unsafe { libc::killpg(pgid, 0) } == 0 {
                terminate(pgid);
                n += 1;
            }
        }
        let _ = std::fs::remove_file(entry.path());
    }
    n
}

/// Encerra os processos filhos (grupo inteiro): usado na interrupção do motor.
pub fn kill_all() {
    for pgid in ACTIVE.lock().unwrap().iter().flatten() {
        killpg(*pgid, libc::SIGTERM);
    }
}

/// O grupo vivo de uma chamada. Se a chamada for abandonada (cancelamento), o Drop encerra o grupo: TERM e, um
/// segundo depois, KILL, para quem ignora o TERM.
struct Group {
    pgid: i32,
    mark: Option<PathBuf>,
    finished: bool,
}

impl Group {
    fn new(pgid: i32, children_dir: Option<&Path>) -> Group {
        ACTIVE.lock().unwrap().get_or_insert_with(HashSet::new).insert(pgid);
        let mark = children_dir.map(|d| d.join(pgid.to_string()));
        if let Some(mark) = &mark {
            let _ = std::fs::write(mark, "");
        }
        Group { pgid, mark, finished: false }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        if !self.finished {
            terminate(self.pgid);
        }
        if let Some(set) = ACTIVE.lock().unwrap().as_mut() {
            set.remove(&self.pgid);
        }
        if let Some(mark) = &self.mark {
            let _ = std::fs::remove_file(mark);
        }
    }
}

pub struct Exit {
    pub code: i32,
    pub timed_out: bool,
    /// O fim do stderr.
    pub stderr: String,
}

fn tail(text: &str, n: usize) -> String {
    let skip = text.chars().count().saturating_sub(n);
    text.chars().skip(skip).collect()
}

/// Roda o CLI, grava o stream cru em `raw_path` e passa cada linha JSON (objeto) a `on_json`.
pub async fn run_process(
    argv: &[String], stdin_text: Option<&str>, cwd: &Path, env: &[(String, String)], timeout: f64, raw_path: &Path,
    children_dir: Option<&Path>, on_json: &mut dyn FnMut(&Value),
) -> Exit {
    let failed = |err: &dyn std::fmt::Display| Exit {
        code: 127,
        timed_out: false,
        stderr: format!("não foi possível iniciar {}: {err}", argv.first().map(String::as_str).unwrap_or("")),
    };
    if let Some(parent) = raw_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let err_path = raw_path.with_extension("err");
    let (Some(program), Ok(err_fh), Ok(mut raw)) = (argv.first(), std::fs::File::create(&err_path), std::fs::File::create(raw_path))
    else {
        return failed(&"sem argv ou sem onde gravar o stream");
    };
    let mut cmd = Command::new(program);
    cmd.args(&argv[1..])
        .current_dir(cwd)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(if stdin_text.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(err_fh);
    // SAFETY: setsid é async-signal-safe; roda no filho, entre o fork e o exec.
    unsafe {
        cmd.pre_exec(|| if libc::setsid() == -1 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
    }
    // CLI fora do PATH, argumento grande demais (E2BIG): erro da chamada, não do motor
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => return failed(&err),
    };
    let pgid = child.id().map_or(0, |id| id as i32);
    let mut group = Group::new(pgid, children_dir);
    let mut stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let mut write_error = None;

    let run = async {
        // O CLI pode morrer antes de ler o prompt (flag inválida, sem login): a escrita falha e a chamada segue
        // até o código de saída, que é o erro de verdade.
        let feed = async {
            if let (Some(mut pipe), Some(text)) = (stdin.take(), stdin_text) {
                let _ = pipe.write_all(text.as_bytes()).await;
                let _ = pipe.shutdown().await;
            }
        };
        let pump = async {
            let mut status = None;
            let Some(stdout) = stdout else { return child.wait().await.ok() };
            let mut reader = BufReader::new(stdout);
            let mut buf: Vec<u8> = Vec::new();
            let mut deadline: Option<Instant> = None;
            // → false se o disco recusou o stream: sem ele não há como conferir a chamada, que termina com erro
            let mut keep = |line: &[u8]| {
                if let Err(err) = std::io::Write::write_all(&mut raw, line) {
                    write_error = Some(err);
                    killpg(pgid, libc::SIGKILL);
                    return false;
                }
                if let Ok(ev) = serde_json::from_slice::<Value>(line) {
                    if ev.is_object() {
                        on_json(&ev);
                    }
                }
                true
            };
            loop {
                tokio::select! {
                    read = reader.read_until(b'\n', &mut buf) => {
                        if !matches!(read, Ok(n) if n > 0) {
                            break;
                        }
                        let kept = keep(&buf);
                        buf.clear();
                        if !kept {
                            break;
                        }
                    }
                    exit = child.wait(), if status.is_none() => {
                        // O principal saiu: o que sobrou no grupo (neto em background) segura o stdout aberto.
                        status = exit.ok();
                        killpg(pgid, libc::SIGTERM);
                        deadline = Some(Instant::now() + DRAIN);
                    }
                    _ = tokio::time::sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                        killpg(pgid, libc::SIGKILL);
                        break;
                    }
                }
            }
            if !buf.is_empty() {
                keep(&buf); // a última linha pode não ter quebra
            }
            match status {
                Some(status) => Some(status),
                None => child.wait().await.ok(),
            }
        };
        tokio::join!(feed, pump).1
    };

    let outcome = tokio::time::timeout(Duration::from_secs_f64(timeout.max(0.0)), run).await;
    let (status, timed_out) = match outcome {
        Ok(status) => (status, false),
        Err(_) => {
            killpg(pgid, libc::SIGKILL);
            (child.wait().await.ok(), true)
        }
    };
    killpg(pgid, libc::SIGKILL); // nada do grupo sobrevive à chamada
    group.finished = true;
    drop(group);
    let code = status.map_or(-1, |s| s.code().unwrap_or_else(|| -s.signal().unwrap_or(1)));
    if let Some(err) = write_error {
        let code = if code == 0 { 1 } else { code };
        return Exit { code, timed_out, stderr: format!("não foi possível gravar o stream em {}: {err}", raw_path.display()) };
    }
    let stderr = std::fs::read(&err_path).map(|b| tail(&String::from_utf8_lossy(&b), 2000)).unwrap_or_default();
    Exit { code, timed_out, stderr }
}
