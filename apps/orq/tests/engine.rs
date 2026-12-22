mod common;

use std::process::Command;

use chrono::NaiveDate;
use common::*;
use orq::council;
use orq::engine::{block_push_env, reset_wait};
use orq::journal::{event_line, steps};
use serde_json::{Value, json};

fn script() -> Value {
    json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()]})
}

#[test]
fn aprovada_no_primeiro_ciclo() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, script(), Queue { tasks: &["01-a", "02-b"], ..Default::default() });
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!((result(&e, "01-a"), result(&e, "02-b")), ("ok".into(), "ok".into()));
    let ty = types(&e);
    assert_eq!(ty.iter().filter(|x| *x == "task_end").count(), 2);
    assert_eq!(ty.last().unwrap(), "run_end");
    assert_eq!(read(cfg.repo().join("a.txt")), "a\na\n");
    let md = read(&e.s.journal_path);
    assert!(md.contains("todas as 2 tarefas ok") && md.contains("Nada exige atenção."), "{md}");
}

#[test]
fn takeover_depois_de_3_ciclos() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [exec_ok()], "planner:review": [changes()], "reviewer:review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!(result(&e, "01-a"), "ok_takeover");
    let execs = of(&e, "exec");
    assert_eq!(execs.iter().map(|x| x["cycle"].as_i64().unwrap()).collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert!(execs[3]["actor"].as_str().unwrap().contains("planejador assumiu"));
    assert!(read(&e.s.journal_path).contains("[ASSUMIDA PELO PLANEJADOR]"));
}

#[test]
fn conselho_desempate_no_plano() {
    let t = tmp();
    let plan_q = json!({"summary": "s", "questions": [question()]});
    let cfg = make_queue(&t.path, json!({"plan": [plan_q, plan()], "execute": [exec_ok()], "review": [approved()],
                                         "voter:vote": [vote("a"), vote("b"), vote("c")], "tiebreak:vote": [vote("b")]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let d = &of(&e, "decision")[0];
    assert_eq!((d["choice"].as_str().unwrap(), d["points"].as_f64().unwrap()), ("b", 2.5));
    assert!(read(e.s.dir.join("01-a/decisions.md")).contains("## Nome? (2,5 pontos)"));
    assert!(read(find(e.s.dir.join("01-a/calls"), "plan-update-", ".prompt.md")).contains("conselho, 2,5 pontos"));
}

#[test]
fn duvida_do_executor() {
    let t = tmp();
    let ask = with(exec_ok(), json!({"_sh": "true", "status": "needs_decision", "commits": [], "questions": [question()]}));
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [ask, exec_ok()], "review": [approved()], "voter:vote": [vote("c")]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let d = &of(&e, "decision")[0];
    assert_eq!((d["choice"].as_str().unwrap(), &d["points"]), ("c", &json!(3)));
    assert!(read(find(e.s.dir.join("01-a"), "exec_answers-", ".prompt.md")).contains("`c` — C"));
}

#[test]
fn arvore_suja_bloqueia_e_para() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, script(), Queue { tasks: &["01-a", "02-b"], ..Default::default() });
    std::fs::write(cfg.repo().join("sujo.txt"), "x").unwrap();
    let e = engine(&t.path, &cfg);
    assert!(!run(&e));
    assert_eq!(result(&e, "01-a"), "blocked");
    assert!(e.s.get("02-b", "phase").is_none()); // on_fail = stop
}

#[test]
fn falha_do_harness() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [{"_error": "fatal", "_message": "boom"}]}));
    let e = engine(&t.path, &cfg);
    assert!(!run(&e));
    assert_eq!(result(&e, "01-a"), "failed");
    assert!(read(&e.s.journal_path).contains("[ERRO]"));
}

#[test]
fn retomada_depois_de_interrupcao() {
    let t = tmp();
    let slow = with(exec_ok(), json!({"_sleep": 30}));
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [slow, exec_ok()], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    run_until(&e, || e.s.get_str("01-a", "phase").as_deref() == Some("exec"));
    let e2 = reopen(&e, &cfg);
    assert!(run(&e2));
    assert_eq!(result(&e2, "01-a"), "ok");
    assert_eq!(of(&e2, "plan").len(), 1); // o plano não foi refeito
}

#[test]
fn tarefa_adicionada_durante_a_execucao() {
    let t = tmp();
    let cfg = make_queue(&t.path, script());
    let e = engine(&t.path, &cfg);
    let queue = cfg.queue_dir.clone();
    *e.after_task.borrow_mut() = Some(Box::new(move |_, id| {
        if id == "01-a" {
            std::fs::write(queue.join("02-nova.md"), "nova").unwrap();
        }
    }));
    assert!(run(&e));
    assert_eq!(result(&e, "02-nova"), "ok");
}

#[test]
fn push_bloqueado() {
    let t = tmp();
    let (remote, repo) = (t.path.join("r.git"), t.path.join("repo"));
    assert!(Command::new("git").args(["init", "-q", "--bare"]).arg(&remote).status().unwrap().success());
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    git(&repo, &["remote", "add", "origin", remote.to_str().unwrap()]);
    commit_empty(&repo, "x");
    let push = |env: Vec<(String, String)>| Command::new("git").arg("-C").arg(&repo).args(["push", "-q", "origin", "HEAD:main"]).envs(env).output().unwrap().status.success();
    assert!(!push(block_push_env(&[repo.clone()]).unwrap()));
    assert!(push(Vec::new()));
}

#[test]
fn tally() {
    let cases: [(&str, usize, Option<(&str, f64)>); 5] = [("aaa", 3, Some(("a", 3.0))), ("bab", 3, Some(("b", 2.0))), ("abc", 3, None), ("aa", 3, Some(("a", 2.0))), ("ab", 3, None)];
    for (votes, n, expected) in cases {
        let votes: Vec<Value> = votes.chars().map(|v| json!({"option_id": v.to_string()})).collect();
        assert_eq!(council::tally(&votes, n), expected.map(|(id, p)| (id.to_string(), p)));
    }
}

#[test]
fn reset_wait_le_o_horario() {
    let now = NaiveDate::from_ymd_opt(2026, 9, 26).unwrap().and_hms_opt(22, 0, 0);
    assert_eq!(reset_wait("limit reached, resets 3am", 1800, now), 5 * 3600 + 120);
    assert_eq!(reset_wait("resets at 11:30 PM", 1800, now), 90 * 60 + 120);
    assert_eq!(reset_wait("sem horário", 1800, now), 1800);
}

// --- verificação determinística ([verify] command) ------------------------------------------------------------
fn verify_queue(t: &Tmp, extra: &str) -> orq::config::Config {
    make_queue_with(&t.path, script(), Queue { extra_toml: extra, ..Default::default() })
}

#[test]
fn verificacao_passa_e_vai_para_a_revisao() {
    let t = tmp();
    let cfg = verify_queue(&t, "[verify]\ncommand = \"echo tudo certo; test -f a.txt\"\n");
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!(result(&e, "01-a"), "ok");
    let v = of(&e, "verify");
    assert_eq!(v.iter().map(|v| (v["cycle"].as_i64().unwrap(), v["ok"].as_bool().unwrap())).collect::<Vec<_>>(), [(1, true)]);
    assert!(read(e.s.dir.join("01-a/verify-1.log")).contains("tudo certo"));
    let review = read(find(e.s.dir.join("01-a/calls"), "review-1-", ".prompt.md"));
    assert!(review.contains("echo tudo certo; test -f a.txt") && review.contains("passou") && review.contains("tudo certo"));
    assert!(read(e.s.dir.join("01-a/report.md")).contains("verificação automática: passou"));
    assert!(event_line(&v[0]).unwrap().starts_with("[VERIFICAÇÃO c1] 01-a: passou"));
}

#[test]
fn verificacao_falha_gasta_um_ciclo_sem_revisao() {
    let t = tmp();
    let cfg = verify_queue(&t, "[verify]\ncommand = 'n=$(wc -l < a.txt); echo \"linhas: $n\"; [ \"$n\" -ge 2 ]'\n");
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!(result(&e, "01-a"), "ok");
    assert_eq!(of(&e, "verify").iter().map(|v| (v["cycle"].as_i64().unwrap(), v["ok"].as_bool().unwrap())).collect::<Vec<_>>(), [(1, false), (2, true)]);
    assert_eq!(of(&e, "review").iter().map(|v| v["cycle"].as_i64().unwrap()).collect::<Vec<_>>(), [2]);
    let fix = read(e.s.dir.join("01-a/fix-2.prompt.md"));
    assert!(fix.contains("linhas: 1") && fix.to_lowercase().contains("verificação"));
}

#[test]
fn verificacao_sempre_falha_termina_falhada_depois_do_takeover() {
    let t = tmp();
    let cfg = verify_queue(&t, "[verify]\ncommand = \"echo quebrou; false\"\n");
    let e = engine(&t.path, &cfg);
    assert!(!run(&e));
    assert_eq!(result(&e, "01-a"), "failed");
    assert_eq!(of(&e, "verify").iter().map(|v| v["cycle"].as_i64().unwrap()).collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert!(of(&e, "review").is_empty());
    assert!(read(e.s.dir.join("01-a/takeover.prompt.md")).contains("quebrou"));
    assert!(of(&e, "task_end")[0]["reason"].as_str().unwrap().to_lowercase().contains("verificação"));
}

#[test]
fn verificacao_com_timeout_conta_como_falha() {
    let t = tmp();
    let cfg = verify_queue(&t, "[loop]\nmax_cycles = 1\n[verify]\ncommand = \"sleep 5\"\ntimeout = \"1s\"\n");
    let e = engine(&t.path, &cfg);
    assert!(!run(&e));
    assert_eq!(of(&e, "verify").iter().map(|v| (v["ok"].as_bool().unwrap(), v["timed_out"].as_bool().unwrap())).collect::<Vec<_>>(), [(false, true), (false, true)]);
}

#[test]
fn retomada_na_fase_de_verificacao() {
    let t = tmp();
    let solto = t.path.join("solto");
    let cfg = verify_queue(&t, &format!("[verify]\ncommand = \"while [ ! -f {} ]; do sleep 0.1; done\"\n", solto.display()));
    let e = engine(&t.path, &cfg);
    run_until(&e, || e.s.get_str("01-a", "phase").as_deref() == Some("verify"));
    std::fs::write(&solto, "").unwrap();
    let e2 = reopen(&e, &cfg);
    assert!(run(&e2));
    assert_eq!(result(&e2, "01-a"), "ok");
    assert_eq!(of(&e2, "exec").len(), 1); // a execução não foi refeita
    assert_eq!(of(&e2, "verify").iter().map(|v| v["ok"].as_bool().unwrap()).collect::<Vec<_>>(), [true]);
}

// --- árvore limpa no fim da execução ----------------------------------------------------------------------------
fn exec_dirty() -> Value {
    with(exec_ok(), json!({"_sh": format!("{COMMIT_A} && echo x > lixo.txt")}))
}

fn cleanup() -> Value {
    with(exec_ok(), json!({"_sh": "rm -f lixo.txt", "commits": [], "summary": "Lixo apagado."}))
}

#[test]
fn arvore_suja_depois_da_execucao_e_arrumada_pelo_executor() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, json!({"plan": [plan()], "execute": [exec_dirty(), cleanup()], "review": [approved()]}), Queue { tasks: &["01-a", "02-b"], ..Default::default() });
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!((result(&e, "01-a"), result(&e, "02-b")), ("ok".into(), "ok".into()));
    assert!(notices(&e, "dirty_tree")[0]["text"].as_str().unwrap().contains("lixo.txt"));
    assert!(read(find(e.s.dir.join("01-a/calls"), "clean-", ".prompt.md")).contains("lixo.txt"));
    assert_eq!(e.s.get_i64("01-a", "cycle", 0), 1); // arrumar não gasta ciclo
    assert!(read(&e.s.journal_path).contains("[ÁRVORE SUJA]"));
}

#[test]
fn arvore_continua_suja_bloqueia() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [exec_dirty(), with(cleanup(), json!({"_sh": "true"}))], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(!run(&e));
    assert_eq!(result(&e, "01-a"), "blocked");
    assert!(of(&e, "task_end")[0]["reason"].as_str().unwrap().contains("lixo.txt"));
    assert!(of(&e, "review").is_empty());
}

#[test]
fn tarefa_ok_sem_commit_gera_aviso() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [with(exec_ok(), json!({"_sh": "true", "commits": []}))], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!(result(&e, "01-a"), "ok");
    assert_eq!(notices(&e, "no_commits").len(), 1);
    assert!(read(&e.s.journal_path).contains("[SEM COMMIT]"));
}

#[test]
fn retomada_na_fase_de_arrumacao() {
    let t = tmp();
    let slow_clean = with(cleanup(), json!({"_sleep": 30}));
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [exec_dirty(), slow_clean, cleanup()], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    run_until(&e, || e.s.get_str("01-a", "phase").as_deref() == Some("clean") && exists(e.s.dir.join("01-a/calls"), "clean-", ".prompt.md"));
    let e2 = reopen(&e, &cfg);
    assert!(run(&e2));
    assert_eq!(result(&e2, "01-a"), "ok");
    assert_eq!(of(&e2, "exec").iter().map(|x| x["cycle"].as_i64().unwrap()).collect::<Vec<_>>(), [1, 1]); // execução + arrumação retomada
}

// --- custo e relatórios ------------------------------------------------------------------------------------------
#[test]
fn custo_por_tarefa_e_por_papel() {
    let t = tmp();
    let plan_q = json!({"summary": "s", "questions": [question()]});
    let script = json!({"plan": [plan_q, plan()], "execute": [exec_ok()], "review": [approved()], "voter:vote": [vote("a")]});
    let cfg = make_queue_with(&t.path, script, Queue { extra_toml: "[narrator]\nauto = false\n", ..Default::default() }); // o narrador tem teste próprio
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    // o fake custa US$ 0,01 por chamada: plano + atualização do plano + revisão; 3 votos unânimes; 1 execução
    let by = e.s.cost_by()["01-a"].clone();
    assert_eq!(by, json!({"planner": 0.03, "voter": 0.03, "executor": 0.01}));
    assert_eq!(e.s.cost(), 0.08); // + o resumo final, fora de tarefa
    assert_eq!(of(&e, "task_end")[0]["cost"], by);
    let md = read(e.s.dir.join("01-a/report.md"));
    assert!(md.contains("planejador US$ 0.03") && md.contains("conselho US$ 0.03") && md.contains("executor US$ 0.01"), "{md}");
}

// --- narrador -----------------------------------------------------------------------------------------------------
fn narrated(e: &orq::engine::Engine, task: &str) -> usize {
    std::fs::read_dir(e.s.dir.join(task).join("calls")).map_or(0, |d| d.flatten().filter(|f| f.file_name().to_string_lossy().starts_with("narrate-") && f.file_name().to_string_lossy().ends_with(".prompt.md")).count())
}

#[test]
fn narrador_resume_a_tarefa_sem_segurar_a_fila() {
    let t = tmp();
    // o narrador dorme mais que a tarefa inteira: a fila termina sem esperar por ele
    let slow = json!({"narrative": "### Feito\nNada.", "_sleep": 30});
    let cfg = make_queue_with(&t.path, json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()], "narrate": [slow]}), Queue { extra_toml: "[narrator]\nauto = true\n", ..Default::default() });
    let e = engine(&t.path, &cfg);
    let started = std::time::Instant::now();
    assert!(run(&e));
    assert!(started.elapsed().as_secs() < 10);
    assert_eq!(narrated(&e, "01-a"), 1); // um por vez: as fases seguintes não empilham outro
    assert!(!e.s.dir.join("01-a/narrative.md").exists());
    assert!(of(&e, "step").iter().all(|s| s["role"] != "narrator")); // não é etapa da tarefa
}

#[test]
fn narrate_escreve_o_resumo_e_falha_so_no_log() {
    let t = tmp();
    let ok = json!({"narrative": "### Feito\n- a.txt criado\n\n### Precisa de você\nNada."});
    let cfg = make_queue_with(&t.path, json!({"plan": [with(plan(), json!({"_sleep": 0.6}))], "execute": [exec_ok()], "review": [approved()],
                                              "narrate": [ok, {"_error": "fatal", "_message": "boom"}]}), Queue { extra_toml: "[narrator]\nauto = true\n", ..Default::default() });
    let e = engine(&t.path, &cfg);
    e.s.send("/narrate 01", "teste").unwrap();
    e.s.send("/narrate 9", "teste").unwrap();
    assert!(run(&e));
    let text = read(e.s.dir.join("01-a/narrative.md"));
    assert!(text.starts_with("### Feito") && text.contains("a.txt criado"), "{text}");
    let prompt_file = find(e.s.dir.join("01-a/calls"), "narrate-", ".prompt.md");
    assert!(read(&prompt_file).contains("Tarefa `01-a`"));
    assert!(notices(&e, "error").is_empty()); // a segunda narração falhou: só o orq.log sabe
    assert!(read(&e.s.log_path).contains("falhou (fatal)"));
    let replies: Vec<String> = e.s.top_map("command_results").values().map(|r| r.to_string()).collect();
    assert!(replies.iter().any(|r| r.contains("resumo pedido ao narrador")) && replies.iter().any(|r| r.contains("tarefa '9' não existe")), "{replies:?}");
    // custo do narrador entra na conta da tarefa
    assert!(e.s.cost_by()["01-a"]["narrator"].as_f64().unwrap() > 0.0);
}

#[test]
fn relatorio_por_tarefa_e_journal_como_resumo() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, script(), Queue { tasks: &["01-a", "02-b"], ..Default::default() });
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let rep = read(e.s.dir.join("01-a/report.md"));
    assert!(rep.contains("## Entrega") && rep.contains("a.txt") && rep.contains("1 file changed"));
    assert!(rep.contains("### Plano") && rep.contains("Criar a.txt."));
    assert!(rep.contains("(plan.md)") && !rep.contains("(01-a/plan.md)")); // link relativo à pasta da tarefa
    let end = &of(&e, "task_end")[0];
    assert_eq!(end["delivery"]["commits"].as_array().unwrap().len(), 1);
    assert!(end["delivery"]["numstat"].as_str().unwrap().ends_with("\ta.txt")); // +/- por arquivo, para o painel
    assert!(read(e.s.dir.join("01-a/activity.log")).contains('\t')); // o histórico da tarefa
    let md = read(&e.s.journal_path);
    assert!(md.contains("(01-a/report.md)") && md.contains("(02-b/report.md)"));
    assert!(!md.contains("### Plano")); // o detalhe fica no report
}

#[test]
fn resumo_llm_no_fim() {
    let t = tmp();
    let cfg = make_queue(&t.path, with(script(), json!({"summary": [{"narrative": "A fila criou a.txt ([01-a](01-a/report.md))."}]})));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let md = read(&e.s.journal_path);
    assert!(md.contains("## O que foi entregue") && md.contains("A fila criou a.txt"));
    let calls = e.fake_calls();
    let req = calls.last().unwrap();
    assert!(req.role.name == "planner" && req.read_only);
    let base = of(&e, "task_start")[0]["base"].as_str().unwrap().to_string();
    assert!(req.prompt.contains(&base) && req.prompt.contains(e.s.dir.to_str().unwrap()));
    let ty = types(&e);
    assert_eq!(ty[ty.len() - 2..], ["run_summary", "run_end"]);
}

#[test]
fn resumo_llm_desligado() {
    let t = tmp();
    let cfg = verify_queue(&t, "[report]\nllm_summary = false\n");
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert!(of(&e, "run_summary").is_empty());
}

#[test]
fn subagent_em_background_morto_retoma_a_sessao_uma_vez() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [{"_error": "background_killed"}, exec_ok()], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!(result(&e, "01-a"), "ok");
    let execs: Vec<_> = e.fake_calls().into_iter().filter(|c| c.name.starts_with("exec-")).collect();
    assert!(execs.len() == 2 && execs[1].resume && execs[1].prompt.contains("subagent em background"));
    assert_eq!(notices(&e, "background_killed").len(), 1);
}

#[test]
fn subagent_em_background_morto_duas_vezes_falha() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [{"_error": "background_killed"}], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(!run(&e));
    assert_eq!(result(&e, "01-a"), "failed");
    assert_eq!(e.fake_calls().iter().filter(|c| c.name.starts_with("exec-")).count(), 2);
}

/// Reprovado na revisão independente, o prompt do takeover seguinte traz esse parecer, não o antigo.
#[test]
fn retry_do_takeover_leva_o_parecer_do_revisor_final() {
    let t = tmp();
    let last = with(changes(), json!({"summary": "revisor final reprovou", "issues": [{"severity": "alta", "where": "b.txt", "what": "faltou-o-b", "fix": "crie b"}]}));
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [exec_ok()], "planner:review": [changes()], "reviewer:review": [last]}));
    let e = engine(&t.path, &cfg);
    assert!(!run(&e));
    assert_eq!(result(&e, "01-a"), "failed");
    let takeover = read(e.s.dir.join("01-a/takeover.prompt.md"));
    assert!(takeover.contains("faltou-o-b") && takeover.contains("revisor final reprovou"));
    assert!(!takeover.contains("[alta] a.txt: x")); // a reprovação do executor (ciclo 3) não é mais a última
}

/// active_s soma só as chamadas (aqui, a execução dorme 1,1 s) e nunca passa da parede.
#[test]
fn tempo_ativo_no_task_end() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [with(exec_ok(), json!({"_sleep": 1.1}))], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let end = &of(&e, "task_end")[0];
    let (active, wall) = (end["active_s"].as_i64().unwrap(), end["duration_s"].as_i64().unwrap());
    assert!(1 <= active && active <= wall, "{active} {wall}");
    assert!(e.s.get("01-a", "active_since").is_none());
}

// --- tempo por etapa ---------------------------------------------------------------------------------------------
#[test]
fn etapas_gravadas_em_ordem_com_duracao() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, json!({"plan": [plan()], "execute": [exec_ok()], "review": [changes(), approved()]}), Queue { extra_toml: "[verify]\ncommand = \"true\"\n", ..Default::default() });
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let st = steps(&e.s.events(), "01-a");
    assert_eq!(st.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["plano", "exec c1", "verif c1", "revisão c1", "exec c2", "verif c2", "revisão c2"]);
    assert_eq!(st.iter().filter(|s| s.kind == "review").map(|s| s.ok).collect::<Vec<_>>(), [Some(false), Some(true)]);
    assert!(st.iter().all(|s| s.dur.unwrap() >= 0.0 && s.start > 0.0));
    let step = &of(&e, "step")[0];
    assert!(step["call"] == "plan" && step["role"] == "planner" && event_line(step).is_none());
    let report = read(e.s.dir.join("01-a/report.md"));
    assert!(report.contains("## Tempo por etapa") && report.contains("plano → exec c1 → verif c1 ✓ → revisão c1 ✗"), "{report}");
    assert!(read(&e.s.journal_path).split("### ").nth(1).unwrap().contains("exec ")); // o resumo por tipo de etapa no journal
}

#[test]
fn conselho_vira_uma_etapa_so() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({"plan": [{"summary": "s", "questions": [question()]}, plan()], "execute": [exec_ok()], "review": [approved()],
                                         "voter:vote": [vote("a"), vote("a"), vote("b")]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    assert_eq!(steps(&e.s.events(), "01-a").iter().map(|s| s.label.clone()).collect::<Vec<_>>(), ["plano", "conselho", "plano (atualização)", "exec c1", "revisão c1"]);
    assert!(!of(&e, "step").iter().any(|x| x["role"] == "voter"));
}

/// Cada narração, na ordem: já havia uma pergunta (evento `ask`) quando a chamada começou?
fn narrations_after_ask(e: &orq::engine::Engine) -> std::rc::Rc<std::cell::RefCell<Vec<bool>>> {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = seen.clone();
    *e.before_call.borrow_mut() = Some(Box::new(move |e, _, role, _| {
        if role == "narrator" {
            log.borrow_mut().push(!of(e, "ask").is_empty());
        }
    }));
    seen
}

/// Bloqueio, falha e conselho dividido: o resumo sai depois de a pergunta abrir, mesmo com outro ainda em curso.
#[test]
fn resumo_da_pergunta_comeca_depois_de_ela_abrir() {
    // o resumo do plano (0,4 s) ainda roda quando a pergunta abre
    let short = |v: Value| with(v, json!({"_sleep": 0.05}));
    let blocked = short(json!({"status": "blocked", "summary": "sem acesso", "commits": [], "checks": [], "pending": []}));
    let split = json!({"summary": "s", "questions": [question()]});
    for (plan_out, exec) in [(plan(), blocked), (plan(), short(json!({"_error": "fatal"}))), (split, exec_ok())] {
        let t = tmp();
        let cfg = make_queue_with(&t.path, json!({"plan": [plan_out], "execute": [exec], "review": [approved()], "voter:vote": [short(vote("a")), vote("a"), vote("b")],
            "ask": [short(json!({"_error": "fatal"}))], "narrate": [{"narrative": "n", "_sleep": 0.4}]}), Queue { intervene: "enabled = true", extra_toml: "[narrator]\nauto = true\n", ..Default::default() });
        let e = engine(&t.path, &cfg);
        let seen = narrations_after_ask(&e);
        run_until(&e, || seen.borrow().contains(&true));
        assert_eq!(*seen.borrow(), [false, true], "{:?}", types(&e));
        let report = read(e.s.dir.join("01-a/report.md"));
        assert!(report.contains("### Pergunta ao usuário"), "{report}"); // o que o narrador lê
    }
}

/// As mensagens do narrador como o painel as lê: o último registro de cada id, na ordem em que apareceram.
fn messages(e: &orq::engine::Engine, task: &str) -> Vec<Value> {
    orq::tui::live::fold_messages(&json_lines(&e.s.dir.join(task).join("narrator.jsonl")))
}

fn json_lines(path: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn narrador_manda_uma_mensagem_por_fase_e_fecha_todas() {
    let t = tmp();
    // cada chamada do narrador demora mais que a fase seguinte: o fechamento de uma não some quando a outra começa
    let say = |m: &str| json!({"message": m, "narrative": "### Feito", "_sleep": 0.15});
    let slow = |v: Value| with(v, json!({"_sleep": 0.05}));
    let cfg = make_queue_with(&t.path, json!({"plan": [slow(plan())], "execute": [slow(exec_ok())], "review": [with(approved(), json!({"_sleep": 1.0}))],
                                              "narrate": [say("- plano"), say("- exec"), say("- revisão")]}), Queue { extra_toml: "[narrator]\nauto = true\n", ..Default::default() });
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let all = messages(&e, "01-a");
    let seen: Vec<(&str, &str, &str)> = all.iter().map(|m| (m["title"].as_str().unwrap(), m["status"].as_str().unwrap(), m["text"].as_str().unwrap())).collect();
    assert_eq!(seen[..2], [("Planejamento", "done", "- plano"), ("Execução · ciclo 1", "done", "- exec")]);
    // a última fecha mesmo com a fila saindo antes da resposta
    assert!(seen.len() == 3 && seen[2].0 == "Revisão · ciclo 1" && seen[2].1 == "done" && !seen[2].2.is_empty(), "{seen:?}");
    assert!(all.iter().all(|m| m["ts"].as_str().unwrap().len() >= 19 && m["ended"].is_string()));
    let prompt = std::fs::read_dir(e.s.dir.join("01-a/calls")).unwrap().flatten().map(|f| f.path())
        .filter(|p| p.to_string_lossy().contains("narrate-") && p.to_string_lossy().ends_with(".prompt.md")).map(read).collect::<String>();
    assert!(prompt.contains("terminada") && prompt.contains("não repita"));
}

#[test]
fn mensagem_da_fase_muda_enquanto_ela_roda() {
    let t = tmp();
    let cfg = make_queue_with(&t.path, json!({"plan": [plan()], "execute": [with(exec_ok(), json!({"_sleep": 30}))], "narrate": [
        {"message": "- plano", "narrative": "n"}, {"message": "- no meio", "narrative": "n"}, {"_error": "fatal"}]}),
        Queue { extra_toml: "[narrator]\nauto = true\nevery = \"1s\"\n", ..Default::default() });
    let e = engine(&t.path, &cfg);
    let exec = || messages(&e, "01-a").into_iter().find(|m| m["title"] == "Execução · ciclo 1");
    let ticks = std::cell::Cell::new(0);
    run_until(&e, || {
        // atividade nova a cada olhada: sem ela, o relógio não gasta uma chamada
        e.s.append_jsonl("01-a", "live.jsonl", json!({"kind": "done"}));
        ticks.set(ticks.get() + 1);
        exec().is_some_and(|m| m["text"] == "- no meio")
    });
    let m = exec().unwrap();
    assert!(m["status"] == "open" && m["updated"].is_string() && m["ended"].is_null(), "{m}"); // motor caiu: fica aberta
    // outro motor: abre outra, a velha não volta
    set_script(&cfg, json!({"plan": [plan()], "execute": [exec_ok()], "review": [approved()], "narrate": [{"_error": "fatal"}]}));
    let e2 = reopen(&e, &cfg);
    assert!(run(&e2));
    let titles = messages(&e2, "01-a").iter().filter(|m| m["title"] == "Execução · ciclo 1").count();
    assert_eq!(titles, 2);
    let last = messages(&e2, "01-a").pop().unwrap();
    assert!(last["status"] == "done" && !last["text"].as_str().unwrap().is_empty(), "{last}"); // falhou: fecha com aviso
}

#[test]
fn atividade_ao_vivo_fica_no_run_dir() {
    let t = tmp();
    let stream = json!(["Vou criar o arquivo.", "› Write a.txt", "✗ exit 1", "(pensando) talvez"]);
    let cfg = make_queue(&t.path, json!({"plan": [plan()], "execute": [with(exec_ok(), json!({"_stream": stream}))], "review": [approved()]}));
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    let live = json_lines(&e.s.dir.join("01-a/live.jsonl"));
    let kinds: Vec<&str> = live.iter().map(|b| b["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["call", "say", "call", "say", "act", "fail", "think", "call", "say"]);
    assert!(live[4]["tool"] == "Write" && live[4]["target"] == "a.txt" && live.iter().all(|b| b["ts"].is_string()));
    assert!(!read(&e.s.stream_path).contains("talvez")); // o stream só leva o raciocínio com [ui] thinking
}

/// Um pedido pendente por tarefa: vários durante um resumo em curso viram um só, depois dele.
#[test]
fn pedidos_de_resumo_durante_outro_viram_um_so() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({"narrate": [{"narrative": "n", "_sleep": 0.1}]})));
    orq::engine::block_on(async {
        assert!(e.launch_narration("01-a"));
        assert!(!e.launch_narration("01-a") && !e.launch_narration("01-a"));
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert!(e.launch_narration("01-a"));
    });
    assert_eq!(e.fake_calls().len(), 2);
}

#[test]
fn verificacao_desligada_nao_gera_resumo() {
    // plano, as duas execuções e a revisão que reprovou; com o comando, mais as duas verificações
    for (verify, expected) in [("", 4), ("[verify]\ncommand = \"true\"\n", 6)] {
        let t = tmp();
        let slow = |v: Value| with(v, json!({"_sleep": 0.15}));
        let cfg = make_queue_with(&t.path, json!({"plan": [slow(plan())], "execute": [slow(exec_ok())], "review": [slow(changes()), slow(approved())]}),
                                  Queue { extra_toml: &format!("[narrator]\nauto = true\n[loop]\nmax_cycles = 2\n{verify}"), ..Default::default() });
        let e = engine(&t.path, &cfg);
        assert!(run(&e));
        let n = e.fake_calls().iter().filter(|c| c.role.name == "narrator").count();
        // a mensagem da última fase é pedida quando a fila já está saindo: pode não chegar a chamar
        assert!(n == expected || n == expected + 1, "verify: {verify:?} → {n}");
    }
}

/// Queda logo depois de uma reprovação: o ciclo novo e a fase dele vão na mesma gravação.
#[test]
fn queda_depois_da_reprovacao_nao_pula_um_ciclo() {
    let t = tmp();
    // a verificação reprova uma vez e some com as regras: o motor cai ao montar a fase seguinte
    let cfg = make_queue_with(&t.path, script(), Queue { extra_toml: "[verify]\ncommand = \"test -e ../ok || { touch ../ok; rm ../fila/regras.md; exit 1; }\"\n", ..Default::default() });
    let (toml, rules) = (cfg.queue_dir.join("orq.toml"), cfg.queue_dir.join("regras.md"));
    std::fs::write(&toml, read(&toml).replace("[run]\n", "[run]\nrules_file = \"regras.md\"\n")).unwrap();
    std::fs::write(&rules, "r\n").unwrap();
    let cfg = load(&cfg.queue_dir);
    let e = engine(&t.path, &cfg);
    assert!(orq::engine::block_on(e.run()).is_err());
    std::fs::write(&rules, "r\n").unwrap();
    let e2 = reopen(&e, &cfg);
    assert_eq!((e2.s.get_i64("01-a", "cycle", 0), e2.s.get_str("01-a", "phase").as_deref()), (2, Some("exec")));
    assert!(run(&e2) && result(&e2, "01-a") == "ok");
    let cycles: Vec<i64> = of(&e2, "exec").iter().map(|x| x["cycle"].as_i64().unwrap()).collect();
    assert_eq!(cycles, [1, 2]); // a correção do ciclo 2 rodou
}
