//! Narrador: o chat do painel (`<tarefa>/narrator.jsonl`, uma mensagem por fase, reescrita enquanto ela roda) e o
//! resumo da aba Tarefa (`<tarefa>/narrative.md`). Só leitura, em segundo plano: nunca segura a fila, e falha vira
//! linha no log.
use std::time::Duration;

use serde_json::{Value, json};

use crate::config::stem;
use crate::engine::{CallOpts, Engine, hms, new_uuid, prompt, tail_lines};
use crate::journal::epoch;
use crate::store::{now_iso, write_atomic};
use crate::val::{g, st};
use crate::view::{phase_label, phase_title};

impl Engine {
    fn narrates(&self) -> bool {
        self.cfg.flag(&["narrator", "auto"], true)
    }

    /// Grava a mensagem como está agora. O arquivo só cresce: o último registro de cada id vale.
    fn put_message(&self, tid: &str, message: &Value) {
        self.s.append_jsonl(tid, "narrator.jsonl", message.clone());
        self.messages.borrow_mut().insert(st(message, "id").to_string(), message.clone());
    }

    fn new_message(&self, tid: &str, title: &str, status: &str) -> String {
        let id = new_uuid();
        self.put_message(tid, &json!({"id": id, "task": tid, "ts": now_iso(), "title": title, "status": status, "text": ""}));
        id
    }

    fn change_message(&self, id: &str, change: impl FnOnce(&mut Value)) {
        let found = self.messages.borrow().get(id).cloned();
        if let Some(mut message) = found {
            change(&mut message);
            self.put_message(&st(&message, "task").to_string(), &message);
        }
    }

    /// A tarefa entrou numa fase que trabalha: abre a mensagem dela, reescrita a cada `[narrator] every`.
    pub(crate) fn message_open(&self, tid: &str, phase: &str) {
        if !self.narrates() {
            return;
        }
        let id = self.new_message(tid, &phase_title(phase, self.s.get_i64(tid, "cycle", 1)), "open");
        self.open_messages.borrow_mut().insert(tid.to_string(), id.clone());
        let every = self.cfg.narrator_every();
        if every == 0 {
            return;
        }
        let (me, tid) = (self.rc(), tid.to_string());
        self.spawn_background(async move {
            let live = me.s.dir.join(&tid).join("live.jsonl");
            let size = || std::fs::metadata(&live).map_or(0, |m| m.len());
            let mut seen = size();
            loop {
                tokio::time::sleep(Duration::from_secs(every)).await;
                if me.open_messages.borrow().get(&tid) != Some(&id) {
                    break;
                }
                let now = size();
                if now != seen && me.s.get(&tid, "active_since").is_some() {
                    seen = now;
                    me.queue_message(&tid, &id);
                }
            }
        });
    }

    /// A fase terminou: a mensagem dela pede o texto definitivo. Sem mensagem aberta, nada.
    pub(crate) fn message_close(&self, tid: &str) -> bool {
        let Some(id) = self.open_messages.borrow_mut().remove(tid) else { return false };
        self.change_message(&id, |m| {
            m["status"] = json!("closing");
            m["ended"] = json!(now_iso());
        });
        self.queue_message(tid, &id);
        true
    }

    /// Uma pergunta abriu: fecha a mensagem da fase (que já conta a pergunta) ou, sem fase aberta, escreve uma avulsa.
    /// `[narrator] auto = false` deixa só o resumo pedido (tecla `n` do painel, `/narrate NN`).
    pub fn narrate_auto(&self, tid: &str) {
        if self.narrates() && !self.message_close(tid) {
            self.narrate_apart(tid, "Pergunta para você");
        }
    }

    /// Pedido do dono: atualiza a mensagem aberta ou escreve uma avulsa. → false se já há uma chamada desta tarefa
    /// em curso: o pedido espera ela terminar.
    pub fn launch_narration(&self, tid: &str) -> bool {
        let open = self.open_messages.borrow().get(tid).cloned();
        match open {
            Some(id) => self.queue_message(tid, &id),
            None => self.narrate_apart(tid, "Resumo pedido"),
        }
    }

    /// Mensagem avulsa, sobre a tarefa até aqui. Uma que ainda espera a vez serve a todos os pedidos.
    fn narrate_apart(&self, tid: &str, title: &str) -> bool {
        let waiting = self.narrate_queue.borrow().get(tid).and_then(|q| q.last().cloned());
        let id = waiting.unwrap_or_else(|| self.new_message(tid, title, "closing"));
        self.queue_message(tid, &id)
    }

    /// Uma chamada por vez em cada tarefa; as mensagens que esperam saem em ordem, cada uma só uma vez.
    fn queue_message(&self, tid: &str, id: &str) -> bool {
        if self.narrations.borrow().get(tid).is_some_and(|job| !job.is_finished()) {
            let mut queues = self.narrate_queue.borrow_mut();
            let queue = queues.entry(tid.to_string()).or_default();
            if !queue.iter().any(|q| q == id) {
                queue.push(id.to_string());
            }
            return false;
        }
        let (me, task, mut next) = (self.rc(), tid.to_string(), Some(id.to_string()));
        let job = self.spawn_background(async move {
            while let Some(id) = next {
                let closing = me.messages.borrow().get(&id).is_some_and(|m| st(m, "status") == "closing");
                let text = me.narrate(&task, &id).await;
                if let Err(why) = &text {
                    me.s.log(&format!("narrador: resumo não escrito ({why})"), &task);
                }
                if closing || text.is_ok() {
                    me.change_message(&id, |m| finish_message(m, text.ok(), closing, "O narrador não respondeu (n pede de novo)."));
                }
                next = me.narrate_queue.borrow_mut().get_mut(&task).filter(|q| !q.is_empty()).map(|q| q.remove(0));
            }
        });
        self.narrations.borrow_mut().insert(tid.to_string(), job);
        true
    }

    /// O motor vai sair: mensagem que esperava o texto definitivo fecha com o que tem.
    pub(crate) fn settle_messages(&self) {
        let waiting: Vec<String> = self.messages.borrow().values().filter(|m| st(m, "status") == "closing").map(|m| st(m, "id").to_string()).collect();
        for id in waiting {
            self.change_message(&id, |m| finish_message(m, None, true, "A execução terminou antes do resumo desta etapa."));
        }
    }

    /// As mensagens já escritas da tarefa, da mais antiga para a mais nova.
    fn previous(&self, tid: &str, id: &str) -> String {
        let mut done: Vec<Value> = self.messages.borrow().values()
            .filter(|m| st(m, "task") == tid && st(m, "id") != id && !st(m, "text").is_empty()).cloned().collect();
        done.sort_by(|a, b| st(a, "ts").cmp(st(b, "ts")));
        let skip = done.len().saturating_sub(3);
        done[skip..].iter().map(|m| format!("[{}]\n{}", st(m, "title"), st(m, "text"))).collect::<Vec<_>>().join("\n\n")
    }

    /// Uma chamada: grava o resumo da tarefa e devolve o texto da mensagem.
    async fn narrate(&self, tid: &str, id: &str) -> Result<String, String> {
        let message = self.messages.borrow().get(id).cloned().unwrap_or_default();
        let file = self.task_files().into_iter().find(|f| stem(f) == tid).ok_or("a tarefa saiu da fila")?;
        let t = self.make_task(&file).map_err(|e| format!("{e:#}"))?;
        let state = self.s.task_state(tid);
        let phase = match (st(&state, "result"), st(&state, "phase")) {
            ("", "") => "ainda não começou".to_string(),
            ("", phase) => phase_label(phase).to_string(),
            (result, _) => format!("terminou ({result})"),
        };
        // só a janela da mensagem: o que aconteceu antes já está nas anteriores (a avulsa olha tudo)
        let apart = st(&message, "status") == "closing" && g(&message, "ended").is_null();
        let from = if apart { 0.0 } else { epoch(st(&message, "ts")) };
        let to = Some(st(&message, "ended")).filter(|e| !e.is_empty()).map_or(f64::MAX, epoch);
        let activity: Vec<String> = tail_lines(&t.dir.join("activity.log"), 400).iter()
            .filter(|l| (from..=to).contains(&epoch(l.split('\t').next().unwrap_or(""))))
            .map(|l| l.splitn(3, '\t').last().unwrap_or("").trim().to_string()).collect();
        let activity = &activity[activity.len().saturating_sub(60)..];
        let previous = self.previous(tid, id);
        let clock = |key: &str| crate::val::slice(st(&message, key), 11, 16).to_string();
        let window = match g(&message, "ended") {
            _ if apart => "a tarefa até agora, com o que está em curso e o que depende do dono".to_string(),
            Value::Null => format!("{}, começou às {} e ainda está em andamento", st(&message, "title"), clock("ts")),
            _ => format!("{}, das {} às {}, terminada", st(&message, "title"), clock("ts"), clock("ended")),
        };
        let text = prompt("narrate", &[
            ("REPO", t.cfg.repo().display().to_string()),
            ("RUN_DIR", self.s.dir.display().to_string()),
            ("TASK_ID", tid.to_string()),
            ("PHASE", phase),
            ("STEP", window),
            ("PREVIOUS", if previous.is_empty() { "(nenhuma ainda)".into() } else { previous }),
            ("TASK", t.text.trim_end_matches('\n').to_string()),
            ("PLAN_FILE", t.plan_file.display().to_string()),
            ("DECISIONS_FILE", t.decisions_file.display().to_string()),
            ("BASE", self.s.get_str(tid, "base").unwrap_or_else(|| "none".into())),
            ("ACTIVITY", if activity.is_empty() { "(nada ainda)".into() } else { activity.join("\n") }),
        ])
        .map_err(|e| format!("{e:#}"))?;
        let opts = CallOpts { ungated: true, read_only: true, ..Default::default() };
        let out = self.call(Some(&t), "narrator", &format!("narrate-{}", hms()), "narrate", &text, opts).await;
        let Ok((Some(out), _)) = out else { return Err("a chamada do narrador falhou".into()) };
        let narrative = st(&out, "narrative").trim();
        if narrative.is_empty() {
            return Err("o narrador devolveu um resumo vazio".into());
        }
        std::fs::create_dir_all(&t.dir).map_err(|e| e.to_string())?;
        write_atomic(&t.dir.join("narrative.md"), &format!("{narrative}\n")).map_err(|e| format!("{e:#}"))?;
        Ok(Some(st(&out, "message").trim()).filter(|m| !m.is_empty()).unwrap_or(narrative).to_string())
    }
}

fn finish_message(message: &mut Value, text: Option<String>, closing: bool, fallback: &str) {
    if closing {
        message["status"] = json!("done");
    }
    match text {
        Some(text) => {
            message["text"] = json!(text);
            message["updated"] = json!(now_iso());
        }
        None if st(message, "text").is_empty() => message["text"] = json!(fallback),
        None => {}
    }
}
