//! Narrador: resume uma tarefa para o dono (feito, fazendo agora, falta, precisa de você) em
//! `<tarefa>/narrative.md`. Só leitura, em segundo plano: nunca segura a fila, e falha vira linha no log.
use crate::config::stem;
use crate::engine::{CallOpts, Engine, hms, prompt, tail_lines};
use crate::store::write_atomic;
use crate::val::st;
use crate::view::phase_label;

impl Engine {
    /// `[narrator] auto = false` deixa só o resumo pedido (tecla `n` do painel, `/narrate NN`).
    pub fn narrate_auto(&self, tid: &str) {
        if self.cfg.flag(&["narrator", "auto"], true) {
            self.launch_narration(tid);
        }
    }

    /// → false se já há um resumo desta tarefa em curso: o pedido espera ele terminar (um só; o mais novo substitui).
    pub fn launch_narration(&self, tid: &str) -> bool {
        if self.narrations.borrow().get(tid).is_some_and(|job| !job.is_finished()) {
            self.narrate_again.borrow_mut().insert(tid.to_string());
            return false;
        }
        let (me, id) = (self.rc(), tid.to_string());
        let job = self.spawn_background(async move {
            loop {
                if let Err(why) = me.narrate(&id).await {
                    me.s.log(&format!("narrador: resumo não escrito ({why})"), &id);
                }
                if !me.narrate_again.borrow_mut().remove(&id) {
                    break;
                }
            }
        });
        self.narrations.borrow_mut().insert(tid.to_string(), job);
        true
    }

    async fn narrate(&self, tid: &str) -> Result<(), String> {
        let file = self.task_files().into_iter().find(|f| stem(f) == tid).ok_or("a tarefa saiu da fila")?;
        let t = self.make_task(&file).map_err(|e| format!("{e:#}"))?;
        let state = self.s.task_state(tid);
        let phase = match (st(&state, "result"), st(&state, "phase")) {
            ("", "") => "ainda não começou".to_string(),
            ("", phase) => phase_label(phase).to_string(),
            (result, _) => format!("terminou ({result})"),
        };
        let activity: Vec<String> = tail_lines(&t.dir.join("activity.log"), 40).iter().map(|l| l.splitn(3, '\t').last().unwrap_or("").trim().to_string()).collect();
        let text = prompt("narrate", &[
            ("REPO", t.cfg.repo().display().to_string()),
            ("RUN_DIR", self.s.dir.display().to_string()),
            ("TASK_ID", tid.to_string()),
            ("PHASE", phase),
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
        write_atomic(&t.dir.join("narrative.md"), &format!("{narrative}\n")).map_err(|e| format!("{e:#}"))
    }
}
