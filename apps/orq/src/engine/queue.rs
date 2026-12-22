//! A fila: planos antecipados (`[plan] ahead`), o laço de tarefas e o resumo final.
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::task::{Asked, Task};
use super::{CallOpts, Engine, Flow, OK_RESULTS, R, hms, prompt};
use crate::config::{parse_duration, stem};
use crate::intervene;
use crate::journal::current_events;
use crate::store::now;
use crate::val::{arr, g, num, slice, st};

impl Engine {
    /// `[run] mode = "assisted"` (o `orq "texto"`): o dono aprova o plano, sem prazo.
    pub fn assisted(&self) -> bool {
        self.cfg.get(&["run", "mode"]).and_then(Value::as_str) == Some("assisted")
    }

    pub fn drafted(&self) -> Vec<PathBuf> {
        self.task_files().into_iter().filter(|f| self.s.get(&stem(f), "draft").is_some()).collect()
    }

    /// Rascunho encadeado: um plano por tarefa pendente, em ordem, cada um lendo os anteriores. Depois, a
    /// aprovação do dono. Rascunho que falha não derruba nada: dali em diante as tarefas planejam na hora delas.
    pub async fn draft_plans(&self) -> R<()> {
        if !(self.cfg.flag(&["plan", "ahead"], false) || self.assisted()) {
            return Ok(());
        }
        let stage = self.s.top("plan_ahead").map(|v| st(&v, "phase").to_string()).unwrap_or_default();
        if stage == "done" {
            return Ok(());
        }
        if stage != "approve" {
            'tasks: for f in self.task_files() {
                let id = stem(&f);
                if self.s.get(&id, "phase").is_some() || self.s.get(&id, "draft").is_some() {
                    continue;
                }
                self.checkpoint().await?;
                self.s.set_top("plan_ahead", json!({"phase": "draft", "task": id, "since": now()}));
                let mut t = self.make_task(&f)?;
                let failed_ask = || self.s.open_ask().filter(|a| st(a, "kind") == "draft" && st(a, "task") == id);
                // resume com a pergunta aberta: volta a ela, sem outra chamada
                while failed_ask().is_some() || !self.draft(&mut t).await? {
                    if !self.assisted() {
                        self.s.notice("error", "O rascunho do plano falhou; esta tarefa e as seguintes planejam quando começarem (ver orq.log).", &id);
                        break 'tasks;
                    }
                    self.ask_draft_retry(&id, failed_ask()).await?;
                }
            }
        }
        self.s.set_top("plan_ahead", json!({"phase": "approve"}));
        let approved = loop {
            match self.approve_plans().await {
                Ok(false) => continue, // o dono pediu outro rascunho: pergunta de novo
                other => break other.map(|_| ()),
            }
        };
        // parar na aprovação também conta como visto: o resume começa a executar. No assistido, só a resposta aprova
        if approved.is_ok() || (matches!(approved, Err(Flow::Stop)) && !self.assisted()) {
            self.s.set_top("plan_ahead", json!({"phase": "done"}));
        }
        approved
    }

    /// Modo assistido, rascunho que falhou: sem plano não há o que aprovar, então o dono decide. Volta quando é para
    /// tentar de novo; parar deixa a pergunta aberta para o `orq resume`.
    async fn ask_draft_retry(&self, id: &str, open: Option<Value>) -> R<()> {
        let mut ask = open.unwrap_or_else(|| {
            let options = vec![json!({"id": "retry", "label": "Tentar de novo"}), json!({"id": "stop", "label": "Parar (orq resume volta a esta pergunta)"})];
            let diagnosis = "O planejador não entregou o plano (ver orq.log). Nada foi executado. Texto livre também tenta de novo, com a sua instrução.";
            intervene::new_ask(id, "draft", "plan", "O rascunho do plano falhou. O que fazer?", diagnosis, options, "retry", None)
        });
        let text = intervene::wait(self, &mut ask).await?.unwrap_or_default();
        let action = intervene::match_option(&ask, &text).map(|o| st(&o, "id").to_string());
        if action.as_deref() == Some("stop") {
            intervene::keep_open(self, &ask, json!({"action": "stop"}));
            return Err(Flow::Stop);
        }
        let note = if action.is_none() { text } else { String::new() };
        if !note.is_empty() {
            self.s.event("note", json!({"text": note, "for_task": id, "command_id": format!("ask-{}", st(&ask, "id"))}));
        }
        self.s.update_task(id, json!({"decision_rounds": 0, "partial_answers": null}));
        intervene::close(self, &ask, json!({"action": "retry", "note": note}));
        Ok(())
    }

    async fn draft(&self, t: &mut Task) -> R<bool> {
        let s = &self.s;
        t.base_prompt = self.base_prompt(t)?;
        let t = &*t;
        let previous: Vec<String> = self.drafted().iter().map(|f| format!("- `{}`: {}", stem(f), s.dir.join(stem(f)).join("plan.md").display())).collect();
        let previous = if previous.is_empty() { "(nenhum: esta é a primeira tarefa da fila)".to_string() } else { previous.join("\n") };
        let before = self.repo_mark(t);
        let plan_file = t.plan_file.display().to_string();
        let text = prompt("plan_draft", &[("BASE", t.base_prompt.clone()), ("PLAN_FILE", plan_file.clone()), ("PREVIOUS", previous)])?;
        let (out, sid) = self.call(Some(t), "planner", "plan-draft", "plan", &text, CallOpts::default()).await?;
        let Some(out) = out else { return Ok(false) };
        self.warn_if_wrote(t, "O planejador", &before);
        s.set(&t.id, "planner_sid", json!(sid));
        self.finish_draft(t, sid, out, false).await
    }

    /// Assistido: o dono respondeu à aprovação com uma instrução; a mesma sessão do planejador refaz o rascunho.
    async fn redraft(&self, t: &Task) -> R<bool> {
        let pending = self.redrafts.borrow_mut().remove(&t.id);
        if let Some(pending) = pending {
            let _ = pending.await; // /plan ainda rodando na mesma sessão: espera terminar
        }
        let before = self.repo_mark(t);
        let sid = self.s.get_str(&t.id, "planner_sid");
        let (text, edits) = (self.revalidate_prompt(t)?, self.plan_edits(t).len());
        self.s.set(&t.id, "partial_answers", Value::Null); // as dúvidas são as do rascunho novo
        let (out, sid) = self.call(Some(t), "planner", &format!("plan-redraft-{}", hms()), "plan", &text, CallOpts::resume(sid)).await?;
        let Some(out) = out else { return Ok(false) };
        self.warn_if_wrote(t, "O planejador", &before);
        let ok = self.finish_draft(t, sid, out, true).await?;
        if ok {
            self.s.set(&t.id, "edits_applied", json!(edits));
        }
        Ok(ok)
    }

    /// O plano que o dono aprovou ainda vale como está? Não, se uma tarefa terminou desde então, se há instrução que
    /// não entrou no plano (um `/plan` que falhou ou levantou dúvida) ou se o texto da tarefa mudou depois dele.
    pub(crate) fn approved_plan_holds(&self, t: &Task) -> bool {
        let events = self.s.events();
        let is = |e: &Value, kind: &str| st(e, "type") == kind && st(e, "task") == t.id;
        let Some(approved) = events.iter().rposition(|e| st(e, "type") == "ask_answer" && st(e, "kind") == "plans" && st(e, "action") == "start") else {
            return false;
        };
        let planned = events.iter().rposition(|e| is(e, "plan")).unwrap_or(0);
        let applied = self.s.get_i64(&t.id, "edits_applied", 0) as usize;
        !(events[approved..].iter().any(|e| st(e, "type") == "task_end")
            || self.plan_edits(t).iter().skip(applied).any(|e| !st(e, "instruction").is_empty())
            || events[planned..].iter().any(|e| is(e, "notice") && st(e, "kind") == "control"))
    }

    /// Resolve as dúvidas de um rascunho e o registra. → false se o conselho ou o planejador falhou.
    async fn finish_draft(&self, t: &Task, sid: Option<String>, mut out: Value, revised: bool) -> R<bool> {
        let s = &self.s;
        let plan_file = t.plan_file.display().to_string();
        loop {
            // dúvidas do rascunho vão ao conselho (e ao dono) já aqui, antes de a fila andar
            let answers = match self.resolve_questions(t, "planejador", &out).await? {
                Asked::Nothing => break,
                Asked::Failed => return Ok(false),
                Asked::Answered(answers) => answers,
            };
            let text = prompt("plan_update", &[("ANSWERS", answers), ("PLAN_FILE", plan_file.clone())])?;
            let (updated, _) = self.call(Some(t), "planner", &format!("plan-update-{}", hms()), "plan", &text, CallOpts::resume(sid.clone())).await?;
            s.set(&t.id, "partial_answers", Value::Null);
            let Some(updated) = updated else { return Ok(false) };
            out = updated;
        }
        s.update_task(&t.id, json!({"draft": "draft", "decision_rounds": 0}));
        let mut ev = json!({"task": t.id, "summary": g(&out, "summary"), "plan_rel": format!("{}/plan.md", t.id), "draft": true});
        if revised {
            ev["revised"] = json!(true);
        }
        s.event("plan", ev);
        Ok(true)
    }

    /// → false se o dono (assistido) respondeu com uma instrução e o rascunho foi refeito: falta aprovar.
    async fn approve_plans(&self) -> R<bool> {
        let assisted = self.assisted();
        let configured = self.cfg.get(&["plan", "approve_timeout"]).map(crate::val::py).unwrap_or_else(|| "30m".into());
        let timeout = parse_duration(&configured)?;
        let mut drafted = self.drafted();
        drafted.retain(|f| self.s.get_str(&stem(f), "draft").as_deref() == Some("draft")); // --retry: as que já rodaram não voltam
        if drafted.is_empty() || (timeout == 0 && !assisted) {
            return Ok(true);
        }
        let mut ask = self.s.top("open_ask").unwrap_or(Value::Null);
        if st(&ask, "kind") != "plans" {
            // resume com a pergunta aberta: a mesma, com o prazo que ela já tinha
            let (question, diagnosis) = if assisted {
                ("Plano pronto. Começar a execução?".to_string(),
                 "Leia o plano no painel (aba Tarefa → Plano; `e` edita) antes de responder. Texto livre pede outro rascunho com \
                  a sua instrução. A execução só começa quando você escolher começar.")
            } else {
                (format!("Planos de {} tarefa(s) prontos. Começar a execução?", drafted.len()),
                 "Leia e ajuste os planos no painel (aba Tarefa → Plano; `e` edita) antes de responder. Sem resposta, a \
                  execução começa sozinha no prazo.")
            };
            let options = vec![
                json!({"id": "start", "label": "Começar a execução"}),
                json!({"id": "stop", "label": "Parar a fila para eu revisar com calma (orq resume continua)"}),
            ];
            let deadline = if assisted { None } else { Some(now() + timeout as f64) };
            ask = intervene::new_ask(&stem(&drafted[0]), "plans", "plan", &question, diagnosis, options, "start", deadline);
        }
        let text = intervene::wait(self, &mut ask).await?;
        let opt = text.as_deref().and_then(|t| intervene::match_option(&ask, t));
        if let (true, Some(text), None) = (assisted, &text, &opt) {
            intervene::close(self, &ask, json!({"action": "replan", "note": text}));
            for f in &drafted {
                let t = self.make_task(f)?;
                self.s.event("plan_edit", json!({"task": t.id, "instruction": text, "command_id": format!("ask-{}", st(&ask, "id"))}));
                if !self.redraft(&t).await? {
                    self.s.notice("error", "O planejador não refez o rascunho; a instrução vale na revalidação.", &t.id);
                }
            }
            return Ok(false);
        }
        if let (Some(text), None) = (&text, &opt) {
            // texto livre: vale como nota para todas as tarefas, e a fila começa
            self.s.event("note", json!({"text": text, "for_task": "", "command_id": format!("ask-{}", st(&ask, "id"))}));
        }
        let action = match (&text, &opt) {
            (None, _) => "timeout".to_string(),
            (_, Some(opt)) => st(opt, "id").to_string(),
            _ => "start".to_string(),
        };
        let note = if opt.is_some() { String::new() } else { text.clone().unwrap_or_default() };
        intervene::close(self, &ask, json!({"action": action, "note": note}));
        if action == "stop" {
            return Err(Flow::Stop);
        }
        Ok(true)
    }

    fn plan_edits(&self, t: &Task) -> Vec<Value> {
        // só as da tentativa atual (--retry)
        current_events(&self.s.events()).into_iter().filter(|e| st(e, "type") == "plan_edit" && st(e, "task") == t.id).cloned().collect()
    }

    fn plan_edits_text(&self, t: &Task) -> String {
        let lines: Vec<String> = self
            .plan_edits(t)
            .iter()
            .map(|e| {
                let what = match st(e, "instruction") {
                    "" => "O dono editou o plano à mão: o texto que está no arquivo é dele.".to_string(),
                    instruction => format!("Instrução do dono: {instruction}"),
                };
                format!("- ({}) {what}", slice(st(e, "ts"), 11, 16))
            })
            .collect();
        if lines.is_empty() { "(nenhum)".into() } else { lines.join("\n") }
    }

    pub(crate) fn revalidate_prompt(&self, t: &Task) -> anyhow::Result<String> {
        prompt("plan_revalidate", &[
            ("PLAN_FILE", t.plan_file.display().to_string()),
            ("TASK", t.text.trim_end_matches('\n').to_string()),
            ("PROGRESS", self.progress(t)),
            ("EDITS", self.plan_edits_text(t)),
        ])
    }

    /// /plan: o planejador refaz o rascunho em segundo plano (só escreve o arquivo do plano). Pedidos para a
    /// mesma tarefa rodam em fila: a sessão é uma só.
    pub fn launch_redraft(&self, tid: &str) {
        let previous = self.redrafts.borrow_mut().remove(tid);
        let (me, id) = (self.rc(), tid.to_string());
        let job = self.spawn_background(async move {
            if let Some(previous) = previous {
                let _ = previous.await;
            }
            let Some(file) = me.task_files().into_iter().find(|f| stem(f) == id) else { return };
            if me.s.get(&id, "phase").is_some() {
                return; // a tarefa começou antes: a instrução entra na revalidação (plan_edits)
            }
            let Ok(t) = me.make_task(&file) else { return };
            let Ok(text) = me.revalidate_prompt(&t) else { return };
            let edits = me.plan_edits(&t).len();
            let opts = CallOpts { sid: me.s.get_str(&id, "planner_sid"), resume: true, ungated: true, ..Default::default() };
            let out = me.call(Some(&t), "planner", &format!("plan-redraft-{}", hms()), "plan", &text, opts).await;
            let Ok((Some(out), _)) = out else {
                me.s.notice("error", "O planejador não refez o rascunho; a instrução vale na revalidação.", &id);
                return;
            };
            // dúvida nova aqui não vai ao conselho: a revalidação, quando a tarefa começar, a levanta de novo
            if arr(&out, "questions").is_empty() {
                me.s.set(&id, "edits_applied", json!(edits));
            }
            me.s.event("plan", json!({"task": id, "summary": g(&out, "summary"), "plan_rel": format!("{id}/plan.md"), "draft": true, "revised": true}));
        });
        self.redrafts.borrow_mut().insert(tid.to_string(), job);
    }

    pub(crate) async fn run_queue(&self) -> R<bool> {
        let s = &self.s;
        let (mut failed, mut stop) = (0, false);
        self.draft_plans().await?;
        while !stop {
            self.checkpoint().await?;
            // relida a cada tarefa: /add entra aqui
            let Some(file) = self.task_files().into_iter().find(|f| !self.handled.borrow().contains(&stem(f))) else { break };
            let id = stem(&file);
            self.handled.borrow_mut().insert(id.clone());
            if s.get_str(&id, "phase").as_deref() != Some("done") {
                if self.budget.get() == Some(0) {
                    return Err(Flow::Stop); // --next atingido com tarefa pendente: para como o /stop, sem run_end
                }
                s.log(&format!("=== tarefa: {}", file.file_name().unwrap_or_default().to_string_lossy()), "");
                self.run_task(&file).await?;
                self.ran.set(self.ran.get() + 1);
                self.budget.set(self.budget.get().map(|n| n - 1));
            }
            if !s.get_str(&id, "result").is_some_and(|r| OK_RESULTS.contains(&r.as_str())) {
                failed += 1;
                if self.cfg.on_fail() == "stop" {
                    stop = true;
                    s.log("on_fail = stop: a fila para aqui", "");
                }
            }
            if let Some(hook) = self.after_task.borrow().as_ref() {
                hook(self, &id);
            }
        }
        self.drain();
        let files = self.task_files();
        let n = files.len();
        let skipped = files.iter().filter(|f| s.get_str(&stem(f), "result").as_deref() == Some("skipped")).count();
        let summary = if stop {
            format!("parada na tarefa que falhou ({failed} com problema)")
        } else if failed != 0 {
            format!("{failed} tarefa(s) com problema")
        } else if skipped != 0 {
            format!("{} tarefa(s) ok, {skipped} pulada(s)", n - skipped)
        } else {
            format!("todas as {n} tarefas ok")
        };
        if self.cfg.flag(&["report", "llm_summary"], true) && s.events().iter().any(|e| st(e, "type") == "task_end") {
            self.summarize().await?;
        }
        let mut by_role: Map<String, Value> = Map::new();
        for roles in s.cost_by().values().filter_map(Value::as_object) {
            for (role, v) in roles {
                let total = by_role.get(role).and_then(num).unwrap_or(0.0) + num(v).unwrap_or(0.0);
                by_role.insert(role.clone(), json!((total * 10000.0).round() / 10000.0));
            }
        }
        s.event("run_end", json!({"result": summary, "cost": format!("{:.4}", s.cost()), "cost_by_role": by_role, "cost_unknown": s.unknown_costs()}));
        s.log(&format!("fim: {summary} · journal: {}", s.journal_path.display()), "");
        self.notify(&format!("orq {} terminou", self.queue_name()), &summary, 3, &[]);
        Ok(failed == 0)
    }

    /// Resumo final escrito pelo planejador (sessão nova, só leitura); falhou, fica o resumo determinístico.
    async fn summarize(&self) -> R<()> {
        let repo = self.cfg.repo().display().to_string();
        let events = self.s.events();
        let starts: Vec<&Value> = events.iter().filter(|e| st(e, "type") == "task_start").collect();
        let repo_of = |e: &Value| Some(st(e, "repo")).filter(|r| !r.is_empty()).unwrap_or(&repo).to_string();
        let base = starts.iter().find(|e| repo_of(e) == repo).map_or("HEAD", |e| st(e, "base")).to_string();
        let bases: Vec<String> = starts.iter().map(|e| format!("{}: {} base {}", st(e, "task"), repo_of(e), st(e, "base"))).collect();
        let text = format!(
            "{}\nRepositórios e bases por tarefa (use cada SHA apenas no respectivo repositório):\n{}",
            prompt("summary", &[("REPO", repo.clone()), ("RUN_DIR", self.s.dir.display().to_string()), ("BASE", base)])?,
            bases.join("\n")
        );
        let opts = CallOpts { read_only: true, ..Default::default() };
        let (out, _) = self.call(None, "planner", &format!("summary-{}", hms()), "summary", &text, opts).await?;
        match out {
            Some(out) => {
                self.s.event("run_summary", json!({"text": g(&out, "narrative")}));
            }
            None => self.s.notice("error", "O resumo final (LLM) falhou; o journal segue com o resumo determinístico.", ""),
        }
        Ok(())
    }
}
