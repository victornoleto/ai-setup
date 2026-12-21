//! Ajustes ao vivo: o painel (ou `orq send`) grava um comando por linha em inbox.jsonl; o motor lê a cada segundo,
//! aplica e responde com o evento control_ack. Mudança na fila, nota e decisão valem já; pausa e parada, no próximo
//! ponto seguro (entre duas chamadas de harness).
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Duration;

use anyhow::{Result, anyhow};
use regex::Regex;
use serde_json::{Value, json};

use crate::config::stem;
use crate::council;
use crate::engine::{CallOpts, Engine, Flow, R, prompt};
use crate::journal::{USER, from_user};
use crate::store::write_atomic;
use crate::val::{arr, g, st, truthy};
use crate::view::{row_for_operator, task_rows, timeline_line};

pub const HELP: &str = "/add <texto> [--after NN] · /skip NN · /unskip NN · /note <texto> [--task NN] · \
                        /decision <qid> <opção ou texto> · /plan NN <instrução> (refaz o rascunho do plano) · \
                        /narrate [NN] (resumo da tarefa) · /pause · /resume · /stop · /ask <texto> (operador) · \
                        /answer <id> <nº ou texto> (responde a pergunta aberta)";

static WORD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z0-9]+").unwrap());
static CMD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^/(\w+)\s*(.*)$").unwrap());
static HEAD_FLAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^--(after|task)[ =](\S+)(?:\s+|$)").unwrap());
static TAIL_FLAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)--(after|task)[ =](\S+)$").unwrap());
static TWO_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^(\S+)\s+(.+)$").unwrap());
static PREFIX_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+[a-z]*").unwrap());
static NUM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+").unwrap());

pub fn slug(text: &str, n: usize) -> String {
    let plain: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect();
    let words: Vec<&str> = WORD_RE.find_iter(&plain).take(n).map(|m| m.as_str()).collect();
    if words.is_empty() { "tarefa".into() } else { words.join("-") }
}

/// '/add texto --after 02' → ('add', {'after': '02'}, 'texto'). A flag só vale no começo ou no fim: no meio do
/// texto, `--task` é parte do que o usuário escreveu (uma nota que cita um comando, por exemplo).
pub fn parse(text: &str) -> (String, BTreeMap<String, String>, String) {
    let text = text.trim();
    let Some(m) = CMD_RE.captures(text) else { return (String::new(), BTreeMap::new(), text.to_string()) };
    let cmd = m[1].to_lowercase();
    let mut rest = m[2].trim().to_string();
    let mut opts = BTreeMap::new();
    loop {
        let found = HEAD_FLAG_RE.captures(&rest).or_else(|| TAIL_FLAG_RE.captures(&rest)).map(|c| {
            let all = c.get(0).unwrap();
            (c[1].to_string(), c[2].to_string(), all.start(), all.end())
        });
        let Some((key, value, start, end)) = found else { break };
        if opts.contains_key(&key) {
            break;
        }
        opts.insert(key, value);
        rest = format!("{}{}", &rest[..start], &rest[end..]).trim().to_string();
    }
    (cmd, opts, rest)
}

fn number(file: &Path) -> String {
    stem(file).split('-').next().unwrap_or("").to_string()
}

/// '2', '02' ou '02-nome' → o arquivo da tarefa.
pub fn find_task(files: &[PathBuf], reference: &str) -> Option<PathBuf> {
    let reference = reference.trim();
    let padded = format!("{reference:0>2}");
    files.iter().find(|f| stem(f) == reference || number(f) == reference || number(f) == padded).cloned()
}

pub fn new_task_name(files: &[PathBuf], text: &str, after: Option<&Path>) -> Result<String> {
    let stems: Vec<String> = files.iter().map(|f| stem(f)).collect();
    let Some(after) = after else {
        let nums: Vec<&str> = stems.iter().filter_map(|s| NUM_RE.find(s).map(|m| m.as_str())).collect();
        let next = nums.iter().filter_map(|n| n.parse::<u64>().ok()).max().map_or(1, |n| n + 1);
        let width = nums.iter().map(|n| n.len()).max().unwrap_or(2);
        return Ok(format!("{next:0width$}-{}.md", slug(text, 5)));
    };
    let after = stem(after);
    let prefix = PREFIX_RE.find(&after).map_or("", |m| m.as_str());
    for letter in 'a'..='z' {
        let candidate = format!("{prefix}{letter}");
        if !stems.iter().any(|s| s.starts_with(&format!("{candidate}-"))) {
            return Ok(format!("{candidate}-{}.md", slug(text, 5)));
        }
    }
    Err(anyhow!("letras esgotadas depois de {after}"))
}

type Applied = (bool, String);

fn no(text: impl Into<String>) -> Result<Applied> {
    Ok((false, text.into()))
}

fn yes(text: impl Into<String>) -> Result<Applied> {
    Ok((true, text.into()))
}

impl Engine {
    pub fn forget_answer(&self, ask_id: &str) {
        let mut answers = self.s.top_map("answers");
        if answers.remove(ask_id).is_some() {
            self.s.set_top("answers", Value::Object(answers));
        }
    }

    pub(crate) async fn control_loop(self: Rc<Self>) {
        let events = self.s.events();
        for (cmd_id, message) in self.s.top_map("pending_ops") {
            if !events.iter().any(|e| st(e, "type") == "operator" && st(e, "id") == cmd_id) {
                self.launch_ask(&cmd_id, message.as_str().unwrap_or(""));
            }
        }
        loop {
            self.drain();
            tokio::time::sleep(Duration::from_secs_f64(self.poll_interval.get())).await;
        }
    }

    pub fn drain(&self) {
        for cmd in self.s.take_inbox() {
            let (id, text) = (st(&cmd, "id"), st(&cmd, "text"));
            if self.s.events().iter().any(|e| st(e, "type") == "control_ack" && st(e, "id") == id) {
                self.s.ack_inbox(&cmd);
                continue;
            }
            // comando ruim nunca derruba o motor
            let (ok, result) = self.apply(text, id).unwrap_or_else(|err| (false, format!("erro: {err}")));
            self.s.event("control_ack", json!({"id": id, "command": text, "ok": ok, "result": result, "source": st(&cmd, "source")}));
            self.s.ack_inbox(&cmd);
        }
    }

    pub(crate) async fn control_checkpoint(&self) -> R<()> {
        self.drain();
        if self.stop.get() {
            return Err(Flow::Stop);
        }
        if self.paused.get() {
            self.s.notice("paused", "Execução pausada no ponto seguro. /resume continua.", "");
            while self.paused.get() && !self.stop.get() {
                if tokio::time::timeout(Duration::from_secs_f64(self.poll_interval.get()), self.resumed.notified()).await.is_err() {
                    self.drain();
                }
            }
            if self.stop.get() {
                return Err(Flow::Stop);
            }
            self.s.notice("resumed", "Execução retomada pelo painel.", "");
        }
        Ok(())
    }

    // --- comandos ---------------------------------------------------------------------------------
    pub fn apply(&self, text: &str, cmd_id: &str) -> Result<Applied> {
        if let Some(done) = self.s.top_map("command_results").get(cmd_id).filter(|_| !cmd_id.is_empty()) {
            return Ok((truthy(&done[0]), done[1].as_str().unwrap_or("").to_string()));
        }
        let result = self.apply_command(text, cmd_id)?;
        self.s.set_top("control", json!({"paused": self.paused.get(), "stop": self.stop.get()}));
        if !cmd_id.is_empty() {
            let mut done = self.s.top_map("command_results");
            done.insert(cmd_id.to_string(), json!([result.0, result.1]));
            self.s.set_top("command_results", Value::Object(done));
        }
        Ok(result)
    }

    fn create_task(&self, text: &str, files: &[PathBuf], after: Option<&Path>, cmd_id: &str, title: &str) -> Result<String> {
        let mut prepared = self.s.top_map("command_files");
        let (name, body) = match prepared.get(cmd_id).filter(|_| !cmd_id.is_empty()) {
            Some(saved) => (saved[0].as_str().unwrap_or("").to_string(), saved[1].as_str().unwrap_or("").to_string()),
            None => {
                let name = new_task_name(files, if title.is_empty() { text } else { title }, after)?;
                let body = format!("{}\n", text.trim_end());
                if !cmd_id.is_empty() {
                    prepared.insert(cmd_id.to_string(), json!([name, body]));
                    self.s.set_top("command_files", Value::Object(prepared));
                }
                (name, body)
            }
        };
        let target = self.cfg.queue_dir.join(&name);
        if target.exists() && std::fs::read_to_string(&target).ok().as_deref() != Some(body.as_str()) {
            return Err(anyhow!("{name} mudou desde a preparação do comando; não foi sobrescrita"));
        }
        write_atomic(&target, &body)?;
        Ok(name)
    }

    fn launch_ask(&self, cmd_id: &str, message: &str) {
        if !self.running_ops.borrow_mut().insert(cmd_id.to_string()) {
            return;
        }
        let (me, id, message) = (self.rc(), cmd_id.to_string(), message.to_string());
        self.spawn_background(async move {
            let _ = me.ask(&id, &message).await;
            me.running_ops.borrow_mut().remove(&id);
        });
    }

    fn apply_command(&self, text: &str, cmd_id: &str) -> Result<Applied> {
        let (cmd, opts, rest) = parse(text);
        let files = self.task_files();
        let s = &self.s;
        let repeated = |kind: &str| !cmd_id.is_empty() && s.events().iter().any(|e| st(e, "type") == kind && st(e, "command_id") == cmd_id);
        match cmd.as_str() {
            "ask" => {
                if rest.is_empty() {
                    return no("uso: /ask <mensagem>");
                }
                let mut pending = s.top_map("pending_ops");
                pending.insert(cmd_id.to_string(), json!(rest));
                s.set_top("pending_ops", Value::Object(pending));
                self.launch_ask(cmd_id, &rest);
                yes("operador consultado; a resposta aparece aqui")
            }
            "add" => {
                if rest.is_empty() {
                    return no("uso: /add <texto da tarefa> [--after NN]");
                }
                let after = match opts.get("after") {
                    Some(reference) => match find_task(&files, reference) {
                        Some(file) => Some(file),
                        None => return no(format!("tarefa {reference} não existe")),
                    },
                    None => None,
                };
                let name = self.create_task(&rest, &files, after.as_deref(), cmd_id, "")?;
                yes(format!("tarefa {} criada na fila", stem(Path::new(&name))))
            }
            "skip" | "unskip" => {
                let Some(file) = find_task(&files, &rest) else { return no(format!("tarefa '{rest}' não existe")) };
                let id = stem(&file);
                let state = s.task_state(&id);
                if cmd == "skip" {
                    if truthy(g(&state, "phase")) {
                        let at = Some(st(&state, "result")).filter(|r| !r.is_empty()).unwrap_or(st(&state, "phase"));
                        return no(format!("{id} já começou ({at}); só tarefa pendente é pulada"));
                    }
                    s.update_task(&id, json!({"phase": "done", "result": "skipped"}));
                    // evento como o de qualquer fim de tarefa: o journal e o resumo final passam a vê-la
                    s.event("task_end", json!({"task": id, "result": "skipped", "reason": "Pulada pelo painel.", "duration_s": 0,
                                               "cycles": 0, "cost": {}, "delivery": {}, "cost_unknown": 0}));
                    return yes(format!("{id} será pulada"));
                }
                if st(&state, "result") != "skipped" {
                    return no(format!("{id} não está pulada"));
                }
                s.drop_task(&id);
                self.handled.borrow_mut().remove(&id);
                s.notice("control", &format!("{id} voltou para a fila (/unskip)."), &id);
                yes(format!("{id} volta para a fila"))
            }
            "note" => {
                if rest.is_empty() {
                    return no("uso: /note <texto> [--task NN]");
                }
                let task = match opts.get("task") {
                    Some(reference) => match find_task(&files, reference) {
                        Some(file) => stem(&file),
                        None => return no(format!("tarefa {reference} não existe")),
                    },
                    None => String::new(),
                };
                if !repeated("note") {
                    s.event("note", json!({"text": rest, "for_task": task, "command_id": cmd_id}));
                }
                yes(format!("nota para {}: entra no próximo prompt", if task.is_empty() { "todas as tarefas" } else { &task }))
            }
            "answer" => {
                let Some(m) = TWO_RE.captures(&rest) else { return no("uso: /answer <id da pergunta> <nº da opção ou texto>") };
                if !s.top("open_ask").is_some_and(|ask| st(&ask, "id") == &m[1]) {
                    return no(format!("a pergunta {} não está aberta", &m[1]));
                }
                let mut answers = s.top_map("answers");
                answers.insert(m[1].to_string(), json!(m[2].trim()));
                s.set_top("answers", Value::Object(answers));
                self.resumed.notify_one();
                yes("resposta recebida")
            }
            "decision" => self.decision(&rest, cmd_id),
            "plan" => {
                let Some(m) = TWO_RE.captures(&rest) else { return no("uso: /plan NN <o que mudar no rascunho do plano>") };
                let Some(file) = find_task(&files, &m[1]) else { return no(format!("tarefa '{}' não existe", &m[1])) };
                let id = stem(&file);
                let state = s.task_state(&id);
                if truthy(g(&state, "phase")) {
                    return no(format!("{id} já começou; mude o rumo dela com /note --task {}", number(&file)));
                }
                if !truthy(g(&state, "draft")) {
                    return no(format!("{id} não tem rascunho de plano ([plan] ahead desligado ou rascunho ainda não escrito)"));
                }
                if !repeated("plan_edit") {
                    s.event("plan_edit", json!({"task": id, "instruction": m[2].trim(), "command_id": cmd_id}));
                }
                self.launch_redraft(&id);
                yes(format!("{id}: o planejador vai refazer o rascunho com a instrução"))
            }
            "narrate" => {
                let current = || files.iter().find(|f| s.get(&stem(f), "phase").is_some_and(|p| p != "done")).cloned();
                let file = if rest.is_empty() { current() } else { find_task(&files, &rest) };
                let Some(file) = file else {
                    return no(if rest.is_empty() { "nenhuma tarefa em curso: diga qual (/narrate NN)".to_string() } else { format!("tarefa '{rest}' não existe") });
                };
                let id = stem(&file);
                if self.launch_narration(&id) {
                    yes(format!("{id}: resumo pedido ao narrador; aparece na aba Resumo do painel"))
                } else {
                    yes(format!("{id}: o narrador já está escrevendo; o resumo pedido sai em seguida"))
                }
            }
            "pause" => {
                self.paused.set(true);
                yes("pausa no próximo ponto seguro (fim da chamada atual)")
            }
            "resume" => {
                self.paused.set(false);
                self.resumed.notify_one();
                yes("execução continua")
            }
            "stop" => {
                self.stop.set(true);
                self.resumed.notify_one();
                yes("para no próximo ponto seguro; continue com orq resume")
            }
            "edit" => no("edição é no painel: tecla e sobre a tarefa pendente (abre o $EDITOR)"),
            _ => no(format!("comando desconhecido. {HELP}")),
        }
    }

    fn decision(&self, rest: &str, cmd_id: &str) -> Result<Applied> {
        let Some(m) = TWO_RE.captures(rest) else { return no("uso: /decision <qid> <id da opção ou texto livre>") };
        let (qid, answer) = (&m[1], m[2].trim());
        let events = self.s.events();
        let Some(orig) = events.iter().rev().find(|e| st(e, "type") == "decision" && st(e, "qid") == qid && !from_user(e)) else {
            return no(format!("decisão '{qid}' não encontrada"));
        };
        let (choice, label) = match arr(orig, "options").iter().find(|o| st(o, "id") == answer) {
            Some(opt) => (st(opt, "id"), st(opt, "label")),
            None => (USER, answer),
        };
        let task = st(orig, "task");
        let (old, old_label, question) = (st(orig, "choice"), st(orig, "label"), st(orig, "question"));
        let why = format!("Trocada pelo usuário (o conselho tinha escolhido `{old}` — {old_label}).");
        council::record_user(&self.s, task, orig, choice, label, &why, cmd_id)?;
        if self.s.get_str(task, "phase").as_deref() != Some("done") {
            return yes(format!("{task} recebe a decisão no próximo prompt"));
        }
        let files = self.task_files();
        let after = find_task(&files, task);
        let text = format!(
            "Ajuste pedido pelo usuário na tarefa `{task}`: a decisão **{question}** foi trocada de `{old}` ({old_label}) para \
             `{choice}` ({label}).\n\nLeia o que a `{task}` fez (`git log`, o plano e o journal da execução em {}) e ajuste o \
             código, os testes e a documentação para a decisão nova. Commits no padrão do repositório.\n",
            self.s.dir.display()
        );
        let name = self.create_task(&text, &files, after.as_deref(), cmd_id, &format!("ajuste decisao {qid}"))?;
        yes(format!("{task} já terminou: criada a tarefa {} para aplicar a decisão", stem(Path::new(&name))))
    }

    /// Texto livre → papel operator (só leitura, sessão nova) → resposta + comandos propostos. O painel só
    /// aplica os comandos com a confirmação do usuário.
    async fn ask(&self, cmd_id: &str, message: &str) -> R<()> {
        let s = &self.s;
        let events = s.events();
        let tasks: Vec<String> = task_rows(&s.state(), &events, None).iter().map(|r| row_for_operator(r, &self.cfg.task_config(&r.id).repo())).collect();
        let decisions: Vec<String> = events
            .iter()
            .filter(|e| st(e, "type") == "decision")
            .map(|e| {
                let options: Vec<String> = arr(e, "options").iter().map(|o| format!("`{}` {}", st(o, "id"), st(o, "label"))).collect();
                format!("- qid `{}` ({}): {} → `{}` {}; opções: {}", st(e, "qid"), st(e, "task"), st(e, "question"), st(e, "choice"), st(e, "label"), options.join(", "))
            })
            .collect();
        let timeline: Vec<String> = events[events.len().saturating_sub(40)..].iter().filter_map(timeline_line).collect();
        let mut task_rules: Vec<(String, String)> = Vec::new();
        for id in self.cfg.task_ids() {
            let cfg = self.cfg.task_config(&id);
            let entry = (cfg.repo().display().to_string(), cfg.rules_text()?);
            if !task_rules.contains(&entry) {
                task_rules.push(entry);
            }
        }
        let rules = format!(
            "{}\nRegras específicas por repositório:\n{}",
            self.rules.borrow().trim_end_matches('\n'),
            task_rules.iter().map(|(repo, text)| format!("{repo}:\n{text}")).collect::<Vec<_>>().join("\n")
        );
        let text = prompt("operator", &[
            ("REPO", self.cfg.repo().display().to_string()),
            ("RUN_DIR", s.dir.display().to_string()),
            ("TASKS", tasks.join("\n")),
            ("DECISIONS", if decisions.is_empty() { "(nenhuma)".into() } else { decisions.join("\n") }),
            ("TIMELINE", timeline.join("\n")),
            ("RULES", rules),
            ("MESSAGE", message.to_string()),
        ])?;
        let (out, _) = self.call(None, "operator", &format!("operator-{cmd_id}"), "operator", &text, CallOpts::background()).await?;
        let out = out.unwrap_or_else(|| json!({"reply": "O operador não respondeu (ver orq.log).", "commands": []}));
        let commands: Vec<&str> = arr(&out, "commands")
            .iter()
            .filter_map(Value::as_str)
            .filter(|c| c.trim().starts_with('/') && !c.starts_with("/ask"))
            .map(str::trim)
            .collect();
        s.event("operator", json!({"id": cmd_id, "text": message, "reply": st(&out, "reply"), "commands": commands}));
        let mut pending = s.top_map("pending_ops");
        pending.remove(cmd_id);
        s.set_top("pending_ops", Value::Object(pending));
        Ok(())
    }
}
