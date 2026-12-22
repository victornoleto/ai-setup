//! A unidade: uma tarefa pelo processo inteiro. A fila (`queue.rs`) é N vezes esta unidade; a execução pontual
//! (`orq "texto"`) é uma fila de uma tarefa só.
use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow};
use serde_json::{Map, Value, json};

use super::{CallOpts, Engine, Flow, OK_RESULTS, Problem, R, git, hms, problem, prompt, read_or, tail_lines, write};
use crate::config::{Config, stem};
use crate::harness::process::run_process;
use crate::journal::{OK_USER, current_events};
use crate::store::{active_seconds, now, now_iso};
use crate::val::{arr, g, py, st, truthy};
use crate::{council, intervene};

macro_rules! phases {
    ($($variant:ident => $name:literal),* $(,)?) => {
        /// A fase de uma tarefa, gravada em state.json antes de rodar. Fase nova sem tratamento não compila.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Phase { $($variant),* }

        impl Phase {
            pub fn as_str(self) -> &'static str {
                match self { $(Phase::$variant => $name),* }
            }

            pub fn parse(text: &str) -> Option<Phase> {
                match text { $($name => Some(Phase::$variant),)* _ => None }
            }
        }
    };
}

phases! {
    Start => "start", Plan => "plan", PlanQuestions => "plan_questions", Exec => "exec",
    ExecQuestions => "exec_questions", ExecAnswers => "exec_answers", Clean => "clean", Verify => "verify",
    Review => "review", ReviewQuestions => "review_questions", Takeover => "takeover",
    TakeoverQuestions => "takeover_questions", TakeoverAnswers => "takeover_answers", FinalClean => "final_clean",
    FinalVerify => "final_verify", FinalReview => "final_review", FinalReviewQuestions => "final_review_questions",
    Done => "done",
}

pub struct Task {
    /// A configuração da fila com o `[tasks.<id>]` desta tarefa aplicado (repositório, regras, verify).
    pub cfg: Config,
    pub id: String,
    pub file: PathBuf,
    pub dir: PathBuf,
    pub text: String,
    pub plan_file: PathBuf,
    pub decisions_file: PathBuf,
    pub base_prompt: String,
}

/// 0 = havia perguntas e todas decididas · 1 = nenhuma pergunta · 2 = falha.
#[derive(PartialEq)]
pub(crate) enum Asked {
    Answered(String),
    Nothing,
    Failed,
}

fn show(path: &Path) -> String {
    path.display().to_string()
}

fn load_out(path: &Path) -> Value {
    serde_json::from_str(&read_or(path, "{}")).unwrap_or_else(|_| json!({}))
}

fn first_lines(text: &str, n: usize) -> String {
    text.lines().take(n).collect::<Vec<_>>().join(" ")
}

impl Engine {
    pub fn make_task(&self, file: &Path) -> anyhow::Result<Task> {
        let id = stem(file);
        let dir = self.s.dir.join(&id);
        std::fs::create_dir_all(dir.join("calls"))?;
        let cfg = self.cfg.task_config(&id);
        if let Some(saved) = self.s.get_str(&id, "repo") {
            if saved != cfg.repo().to_string_lossy() {
                return Err(anyhow!("repositório da tarefa {id} mudou: {saved} → {}", cfg.repo().display()));
            }
        }
        let text = std::fs::read_to_string(file).with_context(|| format!("ler {}", file.display()))?;
        Ok(Task { cfg, plan_file: dir.join("plan.md"), decisions_file: dir.join("decisions.md"), id, file: file.to_path_buf(),
                  dir, text, base_prompt: String::new() })
    }

    pub(crate) fn base_prompt(&self, t: &Task) -> anyhow::Result<String> {
        prompt("_base", &[
            ("REPO", show(&t.cfg.repo())),
            ("TASK_ID", t.id.clone()),
            ("TASK", t.text.trim_end_matches('\n').to_string()),
            ("RULES", t.cfg.rules_text()?.trim_end_matches('\n').to_string()),
            ("PROGRESS", self.progress(t)),
        ])
    }

    pub(crate) fn progress(&self, t: &Task) -> String {
        crate::context::progress(&self.s.events(), &self.task_files(), &t.id)
    }

    pub async fn run_task(&self, file: &Path) -> R<()> {
        let mut t = self.make_task(file)?;
        match self.run_phases(&mut t).await {
            Err(Flow::Ended) => Ok(()),
            other => other,
        }
    }

    /// Grava o fim da tarefa. → o `Flow::Ended` que o chamador devolve.
    pub(crate) fn end(&self, t: &Task, result: &str, reason: &str) -> Flow {
        let s = &self.s;
        let repo = t.cfg.repo();
        let started = s.get_i64(&t.id, "started", now() as i64);
        let base = s.get_str(&t.id, "base").filter(|b| b != "none");
        let delivery = match &base {
            Some(base) => {
                let range = format!("{base}..HEAD");
                json!({"commits": git(&repo, &["log", "--oneline", &range]).lines().collect::<Vec<_>>(),
                       "stat": git(&repo, &["diff", "--stat", &range]),
                       "numstat": git(&repo, &["diff", "--numstat", &range])})
            }
            None => json!({}),
        };
        if OK_RESULTS.contains(&result) && result != "skipped" && base.as_deref() == Some(git(&repo, &["rev-parse", "HEAD"]).as_str()) {
            s.notice("no_commits", "A tarefa terminou ok sem nenhum commit: confira se era isso mesmo.", &t.id);
        }
        s.update_task(&t.id, json!({"phase": "done", "result": result}));
        let unknown: i64 = s.top_map("cost_unknown").get(&t.id).and_then(Value::as_object)
            .map_or(0, |roles| roles.values().filter_map(Value::as_i64).sum());
        s.event("task_end", json!({
            "task": t.id, "repo": show(&repo), "result": result, "reason": reason,
            "duration_s": now() as i64 - started, "cycles": s.get_i64(&t.id, "cycle", 1),
            "active_s": s.get(&t.id, "active_s").and_then(|v| crate::val::num(&v)).unwrap_or(0.0) as i64,
            "cost": s.cost_by().get(&t.id).cloned().unwrap_or_else(|| json!({})), "delivery": delivery,
            "cost_unknown": unknown}));
        Flow::Ended
    }

    async fn run_phases(&self, t: &mut Task) -> R<()> {
        let s = &self.s;
        s.set(&t.id, "repo", json!(show(&t.cfg.repo())));
        let saved = s.get_str(&t.id, "phase").unwrap_or_else(|| "start".into());
        let mut phase = Phase::parse(&saved).ok_or_else(|| anyhow!("fase desconhecida: {saved}"))?;
        if phase == Phase::Done {
            return Ok(());
        }
        if s.get(&t.id, "active_since").is_some() {
            s.set(&t.id, "active_since", Value::Null); // queda no meio de uma chamada: o tempo até aqui não foi trabalho
        }
        loop {
            let open = s.top("open_ask").unwrap_or(Value::Null);
            if st(&open, "task") == t.id && matches!(st(&open, "kind"), "failed" | "blocked") {
                // resume: a mesma pergunta
                let asked = Phase::parse(st(&open, "phase")).ok_or_else(|| anyhow!("fase desconhecida: {}", st(&open, "phase")))?;
                let p = Problem { result: st(&open, "kind").into(), reason: st(&open, "reason").into(), phase: asked };
                phase = self.problem(t, p, Some(open)).await?;
            }
            // só fase que trabalha tem mensagem do narrador: as de passagem (limpeza, perguntas) não mudam nada
            let works = match phase {
                Phase::Plan | Phase::Exec | Phase::ExecAnswers | Phase::Review | Phase::Takeover | Phase::TakeoverAnswers | Phase::FinalReview => true,
                Phase::Verify | Phase::FinalVerify => !t.cfg.verify_command().is_empty(),
                _ => false,
            };
            if works {
                self.message_open(&t.id, phase.as_str());
            }
            let next = match self.step(t, phase).await {
                Err(Flow::Problem(p)) => self.problem(t, p, None).await, // a pergunta ao dono fecha a mensagem ao abrir
                other => other,
            };
            self.message_close(&t.id);
            phase = next?;
        }
    }

    /// Uma fase. → a fase seguinte.
    async fn step(&self, t: &mut Task, phase: Phase) -> R<Phase> {
        let s = &self.s;
        let repo = t.cfg.repo();
        t.base_prompt = self.base_prompt(t)?; // refeito a cada fase: o PROGRESS muda com a fila
        s.set(&t.id, "phase", json!(phase.as_str()));
        if let Some(over) = self.over_budget(t) {
            if s.get(&t.id, "budget_asked").is_none() {
                s.set(&t.id, "budget_asked", json!(true)); // pergunta uma vez por tarefa; retry segue sem perguntar de novo
                return problem("failed", over, phase);
            }
        }
        let t = &*t;
        let cycle = s.get_i64(&t.id, "cycle", 1);
        let psid = s.get_str(&t.id, "planner_sid");
        let label = |role: &str| self.cfg.roles.get(role).map(|r| r.label()).unwrap_or_default();
        let (plan_file, decisions_file) = (show(&t.plan_file), show(&t.decisions_file));
        Ok(match phase {
            Phase::Start => {
                let dirty = git(&repo, &["status", "--porcelain"]);
                if !dirty.is_empty() {
                    s.set(&t.id, "started", json!(now() as i64));
                    return problem("blocked", format!("Árvore de trabalho suja antes de começar: {}", first_lines(&dirty, 5)), Phase::Start);
                }
                let base = Some(git(&repo, &["rev-parse", "HEAD"])).filter(|b| !b.is_empty()).unwrap_or_else(|| "none".into());
                s.update_task(&t.id, json!({"base": base, "started": now() as i64, "cycle": 1}));
                s.event("task_start", json!({"task": t.id, "repo": show(&repo), "base": base, "task_file": show(&t.file)}));
                Phase::Plan
            }
            Phase::Plan => {
                let pending = self.redrafts.borrow_mut().remove(&t.id);
                if let Some(redraft) = pending {
                    let _ = redraft.await; // /plan ainda rodando na mesma sessão: espera terminar
                }
                // só o rascunho recém-aprovado: um "voltar ao plano" depois dele passa pelo planejador
                if self.assisted() && s.get_str(&t.id, "draft").as_deref() == Some("draft") && self.approved_plan_holds(t) {
                    s.set(&t.id, "draft", json!("approved"));
                    return Ok(Phase::Exec); // as dúvidas do rascunho já foram resolvidas (finish_draft)
                }
                let before = self.repo_mark(t);
                let (mut out, mut sid, mut revalidated) = (None, None, false);
                if s.get(&t.id, "draft").is_some() && psid.is_some() {
                    // rascunho antecipado: a mesma sessão confere e atualiza
                    (out, sid) = self.call(Some(t), "planner", "plan-revalidate", "plan", &self.revalidate_prompt(t)?, CallOpts::resume(psid.clone())).await?;
                    revalidated = out.is_some();
                    if !revalidated {
                        s.notice("error", "A revalidação do rascunho falhou; planejando do zero.", &t.id);
                    }
                }
                if out.is_none() {
                    let text = prompt("plan", &[("BASE", t.base_prompt.clone()), ("PLAN_FILE", plan_file)])?;
                    (out, sid) = self.call(Some(t), "planner", "plan", "plan", &text, CallOpts::default()).await?;
                }
                let Some(out) = out else { return problem("failed", "O planejamento falhou (ver orq.log).", Phase::Plan) };
                self.warn_if_wrote(t, "O planejador", &before);
                s.update_task(&t.id, json!({"planner_sid": sid, "draft": if revalidated { json!("revalidated") } else { Value::Null }}));
                self.save_out(t, "plan.out.json", &out)?;
                let mut ev = json!({"task": t.id, "summary": g(&out, "summary"), "plan_rel": format!("{}/plan.md", t.id)});
                if revalidated {
                    ev["revalidated"] = json!(true);
                }
                s.event("plan", ev);
                Phase::PlanQuestions
            }
            Phase::PlanQuestions => {
                let path = t.dir.join("plan.out.json");
                let text = std::fs::read_to_string(&path).with_context(|| format!("ler {}", path.display()))?;
                let out: Value = serde_json::from_str(&text).with_context(|| format!("ler {}", path.display()))?;
                match self.resolve_questions(t, "planejador", &out).await? {
                    Asked::Nothing => Phase::Exec,
                    Asked::Failed => return problem("failed", "O conselho não decidiu uma dúvida do plano.", Phase::PlanQuestions),
                    Asked::Answered(answers) => {
                        let text = prompt("plan_update", &[("ANSWERS", answers), ("PLAN_FILE", plan_file)])?;
                        let (out, _) = self.call(Some(t), "planner", &format!("plan-update-{}", hms()), "plan", &text, CallOpts::resume(psid)).await?;
                        let Some(out) = out else { return problem("failed", "A atualização do plano falhou.", Phase::PlanQuestions) };
                        self.save_out(t, "plan.out.json", &out)?; // volta a conferir perguntas
                        Phase::PlanQuestions
                    }
                }
            }
            Phase::Exec => {
                let esid = s.get_str(&t.id, "exec_sid");
                if s.get(&t.id, "next_exec_prompt").is_none() {
                    let p = t.dir.join("exec.prompt.md");
                    write(&p, &prompt("execute", &[("BASE", t.base_prompt.clone()), ("PLAN_FILE", plan_file), ("DECISIONS_FILE", decisions_file)])?)?;
                    s.update_task(&t.id, json!({"next_exec_prompt": show(&p), "exec_mode": "new"}));
                }
                let resume = s.get_str(&t.id, "exec_mode").as_deref() == Some("resume");
                let next = PathBuf::from(s.get_str(&t.id, "next_exec_prompt").unwrap_or_default());
                let text = std::fs::read_to_string(&next).with_context(|| format!("ler {}", next.display()))?;
                let opts = CallOpts { sid: esid, resume, ..Default::default() };
                let (out, sid) = self.call(Some(t), "executor", &format!("exec-{cycle}-{}", hms()), "execute", &text, opts).await?;
                let Some(out) = out else { return problem("failed", format!("A execução (ciclo {cycle}) falhou."), Phase::Exec) };
                s.update_task(&t.id, json!({"exec_sid": sid, "exec_mode": "resume"}));
                self.save_out(t, &format!("exec-{cycle}.out.json"), &out)?;
                self.exec_event(t, &out, cycle, &format!("executor, {}", label("executor")));
                Phase::ExecQuestions
            }
            // fase própria: `resume` com pergunta aberta não reexecuta
            Phase::ExecQuestions => {
                let out = load_out(&t.dir.join(format!("exec-{cycle}.out.json")));
                self.after_exec(t, &out, Phase::ExecAnswers, Phase::Clean).await?
            }
            Phase::ExecAnswers => {
                let p = t.dir.join(format!("exec_answers-{}.prompt.md", hms()));
                write(&p, &prompt("exec_answers", &[("ANSWERS", std::fs::read_to_string(t.dir.join("answers.last"))?), ("DECISIONS_FILE", decisions_file)])?)?;
                s.set(&t.id, "next_exec_prompt", json!(show(&p)));
                Phase::Exec
            }
            Phase::Clean => {
                self.clean(t, cycle, "executor", s.get_str(&t.id, "exec_sid")).await?;
                Phase::Verify
            }
            Phase::Verify => {
                let (ok, verify_md) = self.verify(t, cycle).await?;
                if ok { Phase::Review } else { self.reject(t, cycle, &verify_md)? }
            }
            Phase::Review => {
                let report = read_or(&t.dir.join(format!("exec-{cycle}.out.json")), "{}");
                self.review(t, "planner", psid, true, &report, "executor", cycle, None).await?;
                Phase::ReviewQuestions
            }
            Phase::ReviewQuestions => {
                let (verdict, review_md) = self.review_outcome(t, "planner", cycle).await?;
                if verdict == "approved" {
                    return Err(self.end(t, "ok", &format!("Aprovada pelo revisor no ciclo {cycle}.")));
                }
                self.reject(t, cycle, &review_md)?
            }
            Phase::Takeover => {
                let text = std::fs::read_to_string(t.dir.join("takeover.prompt.md"))?;
                let (out, _) = self.call(Some(t), "planner", &format!("takeover-{}", hms()), "execute", &text, CallOpts::resume(psid)).await?;
                let Some(out) = out else { return problem("failed", "O takeover do planejador falhou.", Phase::Takeover) };
                self.save_out(t, "takeover.out.json", &out)?;
                self.exec_event(t, &out, cycle + 1, &format!("planejador assumiu, {}", label("planner")));
                Phase::TakeoverQuestions
            }
            Phase::TakeoverQuestions => {
                let out = load_out(&t.dir.join("takeover.out.json"));
                self.after_exec(t, &out, Phase::TakeoverAnswers, Phase::FinalClean).await?
            }
            Phase::TakeoverAnswers => {
                let text = prompt("exec_answers", &[("ANSWERS", std::fs::read_to_string(t.dir.join("answers.last"))?), ("DECISIONS_FILE", decisions_file)])?;
                write(&t.dir.join("takeover.prompt.md"), &text)?;
                Phase::Takeover
            }
            Phase::FinalClean => {
                self.clean(t, cycle + 1, "planner", psid).await?;
                Phase::FinalVerify
            }
            Phase::FinalVerify => {
                let (ok, verify_md) = self.verify(t, cycle + 1).await?;
                if !ok {
                    self.retake(t, &verify_md)?;
                    let reason = format!("A verificação automática falhou depois de o planejador assumir (ver {}/verify-{}.log).", t.id, cycle + 1);
                    return problem("failed", reason, Phase::Takeover);
                }
                Phase::FinalReview
            }
            Phase::FinalReview => {
                let rsid = s.get_str(&t.id, "final_review_sid");
                let report = read_or(&t.dir.join("takeover.out.json"), "{}");
                let resume = rsid.is_some();
                self.review(t, "reviewer", rsid, resume, &report, "planejador, depois de assumir", cycle + 1, Some("final_review_sid")).await?;
                Phase::FinalReviewQuestions
            }
            Phase::FinalReviewQuestions => {
                let (verdict, review_md) = self.review_outcome(t, "reviewer", cycle + 1).await?;
                if verdict == "approved" {
                    let reason = format!("O executor não passou em {} ciclos; o planejador assumiu e um revisor novo aprovou.", self.cfg.max_cycles());
                    return Err(self.end(t, "ok_takeover", &reason));
                }
                self.retake(t, &review_md)?;
                return problem("failed", "Nem o takeover do planejador passou na revisão independente.", Phase::Takeover);
            }
            Phase::Done => return Err(Flow::Ended),
        })
    }

    /// Sem intervenção: encerra a tarefa. Com: pergunta ao usuário e aplica a ação escolhida. → a fase seguinte.
    async fn problem(&self, t: &Task, p: Problem, ask: Option<Value>) -> R<Phase> {
        if !self.cfg.intervene() {
            return Err(self.end(t, &p.result, &p.reason));
        }
        let (action, note) = intervene::failure(self, t, &p, ask).await?;
        if !note.is_empty() {
            self.s.event("note", json!({"text": note, "for_task": t.id}));
        }
        match action.as_str() {
            "retry" => {
                self.s.set(&t.id, "decision_rounds", json!(0));
                Ok(p.phase)
            }
            "replan" => {
                self.s.update_task(&t.id, json!({"exec_sid": null, "next_exec_prompt": null, "exec_mode": null,
                                                  "final_review_sid": null, "cycle": 1, "decision_rounds": 0}));
                Ok(Phase::Plan)
            }
            "accept" => Err(self.end(t, OK_USER, &format!("Aceita pelo usuário. {}", p.reason))),
            "skip" => Err(self.end(t, "skipped", &format!("Pulada pelo usuário. {}", p.reason))),
            _ => Err(Flow::Stop),
        }
    }

    /// Motivo, se a tarefa passou do tempo ativo ou a execução do custo configurados em [loop].
    fn over_budget(&self, t: &Task) -> Option<String> {
        let limit = self.cfg.max_task_seconds();
        let active = active_seconds(&self.s.task_state(&t.id), None);
        if limit != 0 && active > limit as f64 {
            return Some(format!(
                "A tarefa passou do orçamento de tempo ativo ({}): {} min em chamadas e verificações, sem terminar.",
                self.cfg.get(&["loop", "max_task_time"]).map(py).unwrap_or_default(), active as i64 / 60));
        }
        let cost_limit = self.cfg.max_run_cost();
        if cost_limit != 0.0 && self.s.cost() > cost_limit {
            return Some(format!("A execução passou do orçamento de custo (US$ {cost_limit:.2}): US$ {:.2} estimados até aqui.", self.s.cost()));
        }
        None
    }

    /// Entrega reprovada (revisão ou verificação): próximo ciclo do executor ou, no último, o takeover.
    fn reject(&self, t: &Task, cycle: i64, why_md: &str) -> R<Phase> {
        let max = self.cfg.max_cycles();
        if cycle < max {
            let p = t.dir.join(format!("fix-{}.prompt.md", cycle + 1));
            write(&p, &prompt("fix", &[("CYCLE", cycle.to_string()), ("MAX_CYCLES", max.to_string()), ("REVIEW", why_md.to_string())])?)?;
            // a fase vai junto: uma queda entre as duas gravações leria, no `resume`, um parecer do ciclo novo que não existe
            self.s.update_task(&t.id, json!({"cycle": cycle + 1, "next_exec_prompt": show(&p), "phase": Phase::Exec.as_str()}));
            return Ok(Phase::Exec);
        }
        self.retake(t, why_md)?;
        Ok(Phase::Takeover)
    }

    /// O prompt do (próximo) takeover leva sempre a última reprovação: a do executor ou, depois de o planejador
    /// assumir, a da verificação ou do revisor independente (um `retry` do usuário refaz com esse parecer).
    fn retake(&self, t: &Task, why_md: &str) -> anyhow::Result<()> {
        let text = prompt("takeover", &[("MAX_CYCLES", self.cfg.max_cycles().to_string()), ("REVIEW", why_md.to_string())])?;
        write(&t.dir.join("takeover.prompt.md"), &text)
    }

    /// Árvore suja depois da execução: quem executou tem uma chance de arrumar (sem gastar ciclo); senão, bloqueia.
    async fn clean(&self, t: &Task, cycle: i64, role: &str, sid: Option<String>) -> R<()> {
        let repo = t.cfg.repo();
        let dirty = git(&repo, &["status", "--porcelain"]);
        if dirty.is_empty() {
            return Ok(());
        }
        let again = if role == "executor" { Phase::Clean } else { Phase::FinalClean };
        self.s.notice("dirty_tree", &format!("Arquivos sem commit depois da execução: {}", first_lines(&dirty, 10)), &t.id);
        let text = prompt("clean", &[("FILES", dirty)])?;
        let (out, _) = self.call(Some(t), role, &format!("clean-{}", hms()), "execute", &text, CallOpts::resume(sid)).await?;
        let Some(out) = out else { return problem("failed", "A arrumação da árvore depois da execução falhou.", again) };
        let who = if role == "executor" { "executor" } else { "planejador" };
        let label = self.cfg.roles.get(role).map(|r| r.label()).unwrap_or_default();
        self.exec_event(t, &out, cycle, &format!("{who}, {label}, arrumando a árvore"));
        let dirty = git(&repo, &["status", "--porcelain"]);
        if !dirty.is_empty() {
            return problem("blocked", format!("A árvore continuou suja depois da arrumação: {}", first_lines(&dirty, 5)), again);
        }
        Ok(())
    }

    pub(crate) fn repo_mark(&self, t: &Task) -> (String, String) {
        let repo = t.cfg.repo();
        (git(&repo, &["rev-parse", "HEAD"]), git(&repo, &["status", "--porcelain"]))
    }

    /// Plano e revisão só leem; a regra está no prompt, não numa trava. Mexeu no repo: aviso no journal.
    pub(crate) fn warn_if_wrote(&self, t: &Task, who: &str, before: &(String, String)) {
        let after = self.repo_mark(t);
        if &after != before {
            let what = if after.0 != before.0 { "commitou".to_string() } else { format!("deixou arquivos alterados: {}", first_lines(&after.1, 5)) };
            self.s.notice("readonly_wrote", &format!("{who} alterou o repositório numa fase que só deveria ler ({what})."), &t.id);
        }
    }

    /// Roda o `[verify] command` na raiz do repo. → (passou?, texto para o prompt). Sem comando: passa calado.
    async fn verify(&self, t: &Task, cycle: i64) -> R<(bool, String)> {
        let cmd = t.cfg.verify_command();
        if cmd.is_empty() {
            return Ok((true, String::new()));
        }
        self.checkpoint().await?;
        let log = t.dir.join(format!("verify-{cycle}.log"));
        let (started, started_iso) = (now(), now_iso());
        let argv = ["sh".to_string(), "-c".to_string(), format!("exec 2>&1\n{cmd}")];
        let children = self.children_dir.borrow().clone();
        let exit = {
            let _active = super::ActiveGuard::start(&self.s, &t.id);
            run_process(&argv, None, &t.cfg.repo(), &self.task_env(Some(t)), t.cfg.verify_timeout() as f64, &log, children.as_deref(), &mut |_| {}).await
        };
        let _ = std::fs::remove_file(log.with_extension("err")); // stderr já vai junto no log
        let ok = exit.code == 0 && !exit.timed_out;
        let secs = (now() - started) as i64;
        self.s.event("verify", json!({
            "task": t.id, "cycle": cycle, "started": started_iso, "command": cmd, "ok": ok, "exit": exit.code,
            "timed_out": exit.timed_out, "duration_s": secs, "log_rel": format!("{}/verify-{cycle}.log", t.id)}));
        let status = if ok {
            "passou".to_string()
        } else if exit.timed_out {
            "estourou o timeout".to_string()
        } else {
            format!("falhou (código de saída {})", exit.code)
        };
        // passou: o revisor só precisa saber o que rodou
        let tail = tail_lines(&log, if ok { 5 } else { 80 });
        let md = format!("Verificação automática `{cmd}`: {status}, em {secs} s. Últimas linhas da saída:\n\n```\n{}\n```\n", tail.join("\n"));
        write(&t.dir.join(format!("verify-{cycle}.md")), &md)?;
        Ok((ok, md))
    }

    fn exec_event(&self, t: &Task, out: &Value, cycle: i64, actor: &str) {
        let mut ev = json!({"task": t.id, "cycle": cycle, "actor": actor});
        for key in ["status", "summary", "commits", "checks", "pending"] {
            ev[key] = g(out, key).clone();
        }
        self.s.event("exec", ev);
    }

    async fn after_exec(&self, t: &Task, out: &Value, answers_phase: Phase, next: Phase) -> R<Phase> {
        let again = if answers_phase == Phase::ExecAnswers { Phase::Exec } else { Phase::Takeover };
        match st(out, "status") {
            "blocked" => problem("blocked", st(out, "summary"), again),
            "needs_decision" => match self.resolve_questions(t, "executor", out).await? {
                Asked::Answered(answers) => {
                    write(&t.dir.join("answers.last"), &answers)?;
                    Ok(answers_phase)
                }
                Asked::Failed => problem("failed", "O conselho não decidiu uma dúvida do executor.", again),
                Asked::Nothing => Ok(next),
            },
            _ => Ok(next),
        }
    }

    /// A chamada do revisor; o veredito sai de review_outcome, na fase seguinte.
    #[allow(clippy::too_many_arguments)]
    async fn review(&self, t: &Task, role: &str, sid: Option<String>, resume: bool, report: &str, actor: &str, cycle: i64, sid_key: Option<&str>) -> R<()> {
        let before = self.repo_mark(t);
        let text = prompt("review", &[
            ("BASE", t.base_prompt.clone()),
            ("PLAN_FILE", show(&t.plan_file)),
            ("DECISIONS_FILE", show(&t.decisions_file)),
            ("BASE_SHA", self.s.get(&t.id, "base").as_ref().map(py).unwrap_or_else(|| "None".into())),
            ("ACTOR", actor.to_string()),
            ("CYCLE", cycle.to_string()),
            ("EXEC_REPORT", report.to_string()),
            ("VERIFY", read_or(&t.dir.join(format!("verify-{cycle}.md")), "Nenhuma verificação automática configurada.")),
        ])?;
        let opts = CallOpts { sid, resume, ..Default::default() };
        let (out, new_sid) = self.call(Some(t), role, &format!("review-{cycle}-{}", hms()), "review", &text, opts).await?;
        let again = if role == "planner" { Phase::Review } else { Phase::FinalReview };
        let Some(mut out) = out else { return problem("failed", format!("A revisão (ciclo {cycle}) falhou."), again) };
        self.warn_if_wrote(t, "O revisor", &before);
        if let Some(key) = sid_key {
            self.s.set(&t.id, key, json!(new_sid));
        }
        if self.cfg.get(&["test", "force_changes"]).is_some_and(truthy) && role == "planner" {
            out["verdict"] = json!("changes");
            let issue = json!({"severity": "media", "where": "(teste)", "what": "reprovação forçada por test.force_changes", "fix": "nada"});
            match out.get_mut("issues").and_then(Value::as_array_mut) {
                Some(issues) => issues.push(issue),
                None => out["issues"] = json!([issue]),
            }
        }
        self.save_out(t, &format!("review-{cycle}.out.json"), &out)?;
        let label = |role: &str| self.cfg.roles.get(role).map(|r| r.label()).unwrap_or_default();
        let who = if role == "planner" { format!("planejador, {}", label("planner")) } else { format!("revisor em sessão nova, {}", label("reviewer")) };
        let mut ev = json!({"task": t.id, "cycle": cycle, "reviewer": who});
        for key in ["verdict", "summary", "highlights", "issues", "validation"] {
            ev[key] = g(&out, key).clone();
        }
        self.s.event("review", ev);
        Ok(())
    }

    /// Lê o parecer salvo, resolve as dúvidas do revisor. → (veredito, texto para o próximo prompt)
    async fn review_outcome(&self, t: &Task, role: &str, cycle: i64) -> R<(String, String)> {
        let out = load_out(&t.dir.join(format!("review-{cycle}.out.json")));
        let asked = self.resolve_questions(t, "revisor", &out).await?;
        if asked == Asked::Failed {
            let again = if role == "planner" { Phase::Review } else { Phase::FinalReview };
            return problem("failed", "O conselho não decidiu uma dúvida do revisor.", again);
        }
        let issues = arr(&out, "issues");
        let lines: Vec<String> = issues
            .iter()
            .map(|i| format!("- [{}] {}: {} → {}", st(i, "severity"), st(i, "where"), st(i, "what"), st(i, "fix")))
            .collect();
        let mut md = format!("Resumo: {}\n\nProblemas:\n{}", st(&out, "summary"), lines.join("\n"));
        if let Asked::Answered(answers) = asked {
            md += &format!("\n\nDecisões do conselho sobre as dúvidas do revisor:\n{answers}");
        }
        let mut verdict = Some(st(&out, "verdict")).filter(|v| !v.is_empty()).unwrap_or("changes").to_string();
        if verdict == "approved" && issues.iter().any(|i| matches!(st(i, "severity"), "alta" | "media")) {
            self.s.log(&format!("revisão {cycle}: 'approved' com problema alto ou médio aberto; vale como reprovação"), &t.id);
            verdict = "changes".into();
        }
        Ok((verdict, md))
    }

    /// Saída de uma chamada, lida pela fase de perguntas seguinte. Saída nova: as respostas parciais caducam.
    fn save_out(&self, t: &Task, name: &str, out: &Value) -> anyhow::Result<()> {
        write(&t.dir.join(name), &out.to_string())?;
        self.s.set(&t.id, "partial_answers", Value::Null);
        Ok(())
    }

    fn last_decision(&self, qid: &str) -> Option<Value> {
        self.s.events().iter().rev().find(|e| st(e, "type") == "decision" && st(e, "qid") == qid).cloned()
    }

    /// A decisão desta mesma pergunta, gravada depois da última saída da tarefa: o motor caiu antes de registrar a
    /// resposta, e o conselho não precisa votar de novo.
    fn recorded_decision(&self, t: &Task, q: &Value) -> Option<Value> {
        let events = self.s.events();
        current_events(&events)
            .into_iter()
            .rev()
            .filter(|e| st(e, "task") == t.id)
            .take_while(|e| !matches!(st(e, "type"), "plan" | "exec" | "review"))
            .find(|e| st(e, "type") == "decision" && st(e, "qid") == st(q, "id") && st(e, "question") == st(q, "question"))
            .cloned()
    }

    pub(crate) async fn resolve_questions(&self, t: &Task, source: &str, out: &Value) -> R<Asked> {
        let questions = arr(out, "questions");
        if questions.is_empty() {
            return Ok(Asked::Nothing);
        }
        let s = &self.s;
        // None: rodada nova · objeto: `resume` no meio desta rodada
        let saved = s.get(&t.id, "partial_answers").and_then(|v| v.as_object().cloned());
        let rounds = s.get_i64(&t.id, "decision_rounds", 0) + i64::from(saved.is_none());
        let mut done: Map<String, Value> = saved.unwrap_or_default();
        s.update_task(&t.id, json!({"decision_rounds": rounds, "partial_answers": done}));
        let max = self.cfg.max_decision_rounds();
        if rounds > max {
            s.notice("error", &format!("Passou de {max} rodadas de conselho: laço de dúvidas."), &t.id);
            return Ok(Asked::Failed);
        }
        let mut answers = String::new();
        for q in questions {
            let qid = st(q, "id");
            if let Some(answer) = done.get(qid).and_then(Value::as_str) {
                answers += &format!("{answer}\n"); // decidida antes da parada: não volta ao conselho
                continue;
            }
            let open = s.top("open_ask").unwrap_or(Value::Null);
            let missing = || Flow::Fatal(anyhow!("decisão '{qid}' sem evento"));
            let answer = if st(&open, "kind") == "council" && st(&open, "qid") == qid && st(&open, "task") == t.id {
                // resume: sem novo conselho
                intervene::council(self, t, &self.last_decision(qid).ok_or_else(missing)?, Some(open)).await?
            } else {
                let (mut answer, dec) = match self.recorded_decision(t, q) {
                    Some(dec) => (council::answer(t, &dec)?, dec),
                    None => {
                        let Some(answer) = council::decide(self, t, source, q).await? else { return Ok(Asked::Failed) };
                        (answer, self.last_decision(qid).ok_or_else(missing)?)
                    }
                };
                if self.cfg.intervene() && crate::val::num(g(&dec, "points")).is_some_and(|p| p < 3.0) {
                    answer = intervene::council(self, t, &dec, None).await?;
                }
                answer
            };
            done.insert(qid.to_string(), json!(answer));
            s.set(&t.id, "partial_answers", Value::Object(done.clone()));
            answers += &format!("{answer}\n");
        }
        Ok(Asked::Answered(answers))
    }
}
