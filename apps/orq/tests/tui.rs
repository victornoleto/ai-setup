//! O painel sobre o `TestBackend`: o que aparece na tela e o que cada tecla grava na inbox.
mod common;

use std::path::Path;

use common::*;
use orq::tui::app::{App, Outcome, Tab};
use orq::tui::compose::{Composer, Kind};
use orq::tui::{markdown, model};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{Value, json};

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| app.draw(f)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..height {
        let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
        out.push_str(row.trim_end());
        out.push('\n');
    }
    if std::env::var_os("ORQ_SHOW").is_some() {
        println!("┌{}┐\n{out}└{}┘", "─".repeat(width as usize), "─".repeat(width as usize));
    }
    out
}

fn press(app: &mut App, code: KeyCode) -> Outcome {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn inbox(dir: &Path) -> Vec<String> {
    read(dir.join("inbox.jsonl")).lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["text"].as_str().unwrap().to_string()).collect()
}

fn plain(lines: &[ratatui::text::Line]) -> Vec<String> {
    lines.iter().map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect()).collect()
}

fn finished(t: &Tmp) -> std::rc::Rc<orq::engine::Engine> {
    let valida = with(approved(), json!({"validation": ["Abra a.txt: deve ter a linha `a`."]}));
    let cfg = make_queue_with(&t.path, json!({"plan": [plan()], "execute": [exec_ok()], "review": [valida]}), Queue { tasks: &["01-a", "02-b"], ..Default::default() });
    let e = engine(&t.path, &cfg);
    assert!(run(&e));
    e
}

#[test]
fn markdown_cabe_na_largura() {
    let md = "# Título\n\nUm parágrafo com **negrito**, `código` e texto bastante longo para quebrar em mais de uma linha.\n\n\
              - item um\n- item dois com texto longo o bastante para continuar na linha de baixo\n  1. sub\n\n\
              > citação\n\n| Coluna | Outra coluna bem maior |\n|---|---|\n| a | texto de célula que não cabe e precisa quebrar |\n\n\
              ```sh\ncargo test --all\n```\n";
    for width in [24, 40, 80] {
        let lines = markdown::render(md, width);
        let text = plain(&lines);
        assert!(lines.iter().all(|l| l.width() <= width), "{width}: {text:#?}");
        assert_eq!(text[0], "Título");
        assert!(text.iter().any(|l| l.starts_with("• item um")));
        assert!(text.iter().any(|l| l.contains("1. sub")));
        assert!(text.iter().any(|l| l.starts_with("│ citação")));
        assert!(text.iter().any(|l| l.contains("│") && l.contains("Coluna")) && text.iter().any(|l| l.contains("┼")));
        assert!(text.iter().any(|l| l.starts_with("▏ cargo test")));
        assert!(!text.iter().any(|l| l.contains("**") || l.contains('`')));
    }
    assert_eq!(markdown::wrap_plain("palavra-enorme-sem-espaço", 10), ["palavra-en", "orme-sem-e", "spaço"]);
}

#[test]
fn visao_lista_as_tarefas_com_simbolo_e_palavra() {
    let t = tmp();
    let e = finished(&t);
    let mut app = App::new(&e.s.dir, false);
    let out = screen(&mut app, 120, 30);
    assert!(out.contains("✓ terminou"), "{out}");
    assert!(out.contains("2/2 tarefas") && out.contains("✓ 01-a  ok") && out.contains("✓ 02-b  ok"));
    assert!(out.contains("Visão") && out.contains("Linha do tempo") && out.contains("Journal"));
    assert!(out.contains("Como validar") && out.contains("Abra a.txt")); // sem resumo do narrador: o report da tarefa
    let narrow = screen(&mut app, 70, 20);
    assert!(narrow.contains("✓ 01-a  ok") && !narrow.contains("Como validar")); // tela estreita: só a lista
    assert!(screen(&mut app, 30, 6).contains("Janela pequena demais"));
}

#[test]
fn abas_e_secoes_da_tarefa() {
    let t = tmp();
    let e = finished(&t);
    let mut app = App::new(&e.s.dir, false);
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab, Tab::Task);
    press(&mut app, KeyCode::Right);
    assert!(screen(&mut app, 110, 30).contains("Sem plano ainda")); // o harness fake não grava o arquivo do plano
    std::fs::write(e.s.dir.join("01-a/plan.md"), "# Plano da 01\n\n1. Criar `a.txt`\n").unwrap();
    let out = screen(&mut app, 110, 30);
    assert!(out.contains("Tarefa 01-a") && out.contains("Plano da 01") && out.contains("1. Criar a.txt"), "{out}");
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Right);
    let out = screen(&mut app, 110, 30);
    assert!(out.contains("fluxo: plano") && out.contains("Custo estimado"), "{out}");
    press(&mut app, KeyCode::Right);
    assert!(screen(&mut app, 110, 30).contains("a.txt"));
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.task_id().as_deref(), Some("02-b"));
    press(&mut app, KeyCode::Char('s'));
    assert!(screen(&mut app, 110, 30).contains("▶ seguindo o fim"));
    press(&mut app, KeyCode::Up);
    assert!(screen(&mut app, 110, 30).contains("⏸ parado 1 linhas atrás"));
    press(&mut app, KeyCode::Char('l'));
    let out = screen(&mut app, 110, 30);
    assert!(out.contains("[REVISÃO]") || out.contains("02-b"), "{out}");
    press(&mut app, KeyCode::Enter);
    assert!(screen(&mut app, 110, 30).contains("Detalhe"));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('j'));
    assert!(screen(&mut app, 110, 30).contains("Leia primeiro"));
    press(&mut app, KeyCode::Char('?'));
    assert!(screen(&mut app, 110, 30).contains("Teclas"));
    press(&mut app, KeyCode::Esc);
    assert!(matches!(press(&mut app, KeyCode::Char('q')), Outcome::Quit));
}

#[test]
fn pergunta_aberta_responde_pelo_numero() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    e.s.event("run_start", json!({"queue": "q", "repo": "/r", "max_cycles": 3}));
    e.s.set_top("open_ask", json!({"id": "ab12cd34", "task": "01-a", "kind": "failed", "question": "Refazer ou pular?", "diagnosis": "O plano falhou.",
                                   "recommended": "retry", "opened": orq::store::now(), "options": [{"id": "retry", "label": "Refazer"}, {"id": "skip", "label": "Pular"}]}));
    let mut app = App::new(&e.s.dir, false);
    let out = screen(&mut app, 100, 30);
    assert!(out.contains("! Precisa de você · 01-a · falhou") && out.contains("Refazer ou pular?") && out.contains("Por quê: O plano falhou."), "{out}");
    assert!(out.contains("1  Refazer  ★ recomendada") && out.contains("2  Pular") && out.contains("⏸ esperando você"));
    press(&mut app, KeyCode::Char('7'));
    assert!(screen(&mut app, 100, 30).contains("a pergunta tem 2 opções"));
    assert!(!e.s.inbox_path.exists());
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(inbox(&e.s.dir), ["/answer ab12cd34 2"]);
    // no compositor, o texto é a resposta
    press(&mut app, KeyCode::Char('i'));
    type_text(&mut app, "refaça com a API v2");
    assert!(screen(&mut app, 100, 30).contains("envia: /answer ab12cd34 refaça com a API v2"));
    press(&mut app, KeyCode::Enter);
    assert_eq!(inbox(&e.s.dir)[1], "/answer ab12cd34 refaça com a API v2");
}

#[test]
fn compositor_monta_o_comando() {
    let ids = ["01-a".to_string(), "02-b".to_string()];
    let key = |c: &mut Composer, code| { c.on_key(KeyEvent::new(code, KeyModifiers::NONE)); };
    let write = |c: &mut Composer, text: &str| text.chars().for_each(|ch| key(c, KeyCode::Char(ch)));
    let mut c = Composer::new(&ids, Some("02-b"), None, false);
    assert!(c.kind() == Kind::Note && c.command().unwrap_err().contains("texto"));
    write(&mut c, "use a API v2");
    assert_eq!(c.command().unwrap(), "/note --task 02-b use a API v2");
    assert_eq!(orq::control::parse(&c.command().unwrap()).2, "use a API v2");
    key(&mut c, KeyCode::Tab);
    assert_eq!(c.command().unwrap(), "/ask use a API v2");
    key(&mut c, KeyCode::Tab);
    assert_eq!(c.command().unwrap(), "/add --after 02-b use a API v2");
    key(&mut c, KeyCode::Tab);
    assert_eq!(c.command().unwrap(), "/plan 02-b use a API v2");
    key(&mut c, KeyCode::Tab);
    assert_eq!(c.command().unwrap(), "/skip 02-b");
    key(&mut c, KeyCode::Tab);
    assert_eq!(c.command().unwrap(), "/pause");
    key(&mut c, KeyCode::Tab);
    assert_eq!(c.command().unwrap(), "/stop");
    key(&mut c, KeyCode::Tab);
    c.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL)); // depois da última tarefa, a fila inteira
    assert_eq!(c.command().unwrap(), "/note use a API v2");
    for _ in 0..4 {
        key(&mut c, KeyCode::Tab);
    }
    assert!(c.kind() == Kind::Skip && c.command().unwrap_err().contains("tarefa"));
    assert_eq!(Composer::new(&ids, None, None, true).kinds.iter().map(|k| k.label(true)).filter(|l| *l == "continuar").count(), 1);
    let mut raw = Composer::new(&ids, Some("01-a"), None, false);
    write(&mut raw, "/unskip 01");
    assert_eq!(raw.command().unwrap(), "/unskip 01");
}

#[test]
fn teclas_gravam_na_inbox_e_o_operador_pede_confirmacao() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    e.s.event("run_start", json!({"queue": "q", "repo": "/r", "max_cycles": 3}));
    let mut app = App::new(&e.s.dir, false);
    press(&mut app, KeyCode::Char('p'));
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(inbox(&e.s.dir), ["/pause", "/narrate 01-a"]);
    assert!(screen(&mut app, 100, 24).contains("motor parado: vale no próximo orq resume"));
    press(&mut app, KeyCode::Char('i'));
    press(&mut app, KeyCode::Tab);
    type_text(&mut app, "pule a 01");
    let out = screen(&mut app, 100, 24);
    assert!(out.contains("Instrução") && out.contains("‹ 01-a ›") && out.contains("envia: /ask pule a 01"), "{out}");
    press(&mut app, KeyCode::Enter);
    let sent: Value = serde_json::from_str(read(&e.s.inbox_path).lines().last().unwrap()).unwrap();
    assert_eq!(sent["text"], "/ask pule a 01");
    e.s.event("operator", json!({"id": sent["id"], "reply": "Vou pular a 01.", "commands": ["/skip 01"]}));
    app.refresh();
    let out = screen(&mut app, 100, 24);
    assert!(out.contains("Operador") && out.contains("Vou pular a 01.") && out.contains("/skip 01") && out.contains("y aplica"), "{out}");
    press(&mut app, KeyCode::Char('y'));
    let last: Value = serde_json::from_str(read(&e.s.inbox_path).lines().last().unwrap()).unwrap();
    assert!(last["text"] == "/skip 01" && last["source"] == "operador (confirmado)");
}

#[test]
fn editar_tarefa_pendente_e_plano_em_rascunho() {
    let t = tmp();
    let cfg = make_queue(&t.path, json!({}));
    let e = engine(&t.path, &cfg);
    let mut app = App::new(&e.s.dir, false);
    let Outcome::Edit(job) = press(&mut app, KeyCode::Char('e')) else { panic!("não abriu o editor") };
    assert!(job.path == cfg.queue_dir.join("01-a.md") && !job.plan);
    let before = read(&job.path);
    std::fs::write(&job.path, "  \n").unwrap();
    app.edited(&job, &before);
    assert_eq!(read(&job.path), before); // vazio é desfeito
    std::fs::write(&job.path, "novo texto\n").unwrap();
    app.edited(&job, &before);
    assert_eq!(notices(&e, "control").len(), 1);
    // o plano só é editado em rascunho
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Right);
    assert!(matches!(press(&mut app, KeyCode::Char('e')), Outcome::Continue));
    assert!(screen(&mut app, 100, 24).contains("ainda não tem rascunho de plano"));
    std::fs::create_dir_all(e.s.dir.join("01-a")).unwrap();
    std::fs::write(e.s.dir.join("01-a/plan.md"), "# Plano\n").unwrap();
    e.s.set("01-a", "draft", json!(true));
    app.refresh();
    let Outcome::Edit(job) = press(&mut app, KeyCode::Char('e')) else { panic!("não abriu o plano") };
    std::fs::write(&job.path, "# Plano do dono\n").unwrap();
    app.edited(&job, "# Plano\n");
    assert_eq!(of(&e, "plan_edit")[0]["manual"], true);
    e.s.set("01-a", "phase", json!("exec"));
    app.refresh();
    assert!(matches!(press(&mut app, KeyCode::Char('e')), Outcome::Continue));
    assert!(screen(&mut app, 100, 24).contains("já começou"));
}

#[test]
fn etapas_e_tempo_por_ferramenta() {
    let t = tmp();
    let calls = t.path.join("01-a/calls");
    std::fs::create_dir_all(&calls).unwrap();
    let ev = |ts: &str, content: Value| json!({"timestamp": format!("2026-11-12T10:00:{ts}Z"), "message": {"content": [content]}}).to_string();
    let stream = [
        ev("00", json!({"type": "text", "text": "x"})),
        ev("10", json!({"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "cargo test"}})),
        ev("40", json!({"type": "tool_result", "tool_use_id": "t1"})),
        ev("42", json!({"type": "tool_use", "id": "t2", "name": "Read", "input": {}})),
        ev("47", json!({"type": "tool_result", "tool_use_id": "t2"})),
        ev("50", json!({"type": "text", "text": "fim"})),
    ];
    std::fs::write(calls.join("exec-1.stream.jsonl"), stream.join("\n")).unwrap();
    let mut cache = model::SplitCache::new();
    let split = model::tool_split(&calls.join("exec-1.stream.jsonl"), &mut cache);
    assert_eq!(split, [("modelo".to_string(), 15), ("build/test".to_string(), 30), ("leitura/edição".to_string(), 5)]);
    assert!(model::tool_split(&calls.join("nada.jsonl"), &mut cache).is_empty());
    // run antiga, sem evento step: as etapas vêm dos calls/, votos do mesmo qid viram um conselho
    for (name, ms) in [("plan", 60000), ("exec-1", 120000), ("vote-nome-1", 5000), ("vote-nome-2", 7000)] {
        std::fs::write(calls.join(format!("{name}.json")), json!({"duration_ms": ms}).to_string()).unwrap();
    }
    let rows = model::task_steps(&t.path, &json!({"tasks": {"01-a": {"phase": "review", "cycle": 1, "active_since": 100.0}}}), &[], "01-a", 130.0, &mut cache);
    let labels: Vec<&str> = rows.iter().map(|r| r.step.label.as_str()).collect();
    assert_eq!(labels.len(), 4, "{labels:?}");
    assert!(labels.contains(&"conselho") && rows.last().unwrap().running && rows.last().unwrap().step.dur == Some(30.0));
    let text: Vec<String> = model::steps_lines(&rows).into_iter().map(|l| l.0).collect();
    assert!(text[0].starts_with("fluxo: ") && text.iter().any(|l| l.starts_with("▶ ") && l.contains("em curso")), "{text:#?}");
    assert!(text.iter().any(|l| l.contains("build/test 30 s")), "{text:#?}");
}

/// A proposta do operador espera a janela aberta fechar: não apaga o texto nem aproveita uma tecla dele.
#[test]
fn proposta_do_operador_espera_a_janela_aberta_fechar() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    let mut app = App::new(&e.s.dir, false);
    let mut ids = Vec::new();
    for text in ["pule", "anote"] {
        press(&mut app, KeyCode::Char('i'));
        press(&mut app, KeyCode::Tab);
        type_text(&mut app, text);
        press(&mut app, KeyCode::Enter);
        ids.push(serde_json::from_str::<Value>(read(&e.s.inbox_path).lines().last().unwrap()).unwrap()["id"].clone());
    }
    press(&mut app, KeyCode::Char('i')); // já escreve a próxima instrução
    type_text(&mut app, "use a");
    e.s.event("operator", json!({"id": ids[0], "reply": "primeira", "commands": ["/skip 01"]}));
    e.s.event("operator", json!({"id": ids[1], "reply": "segunda", "commands": ["/note x"]}));
    app.refresh();
    type_text(&mut app, " versao");
    assert_eq!(inbox(&e.s.dir), ["/ask pule", "/ask anote"]);
    assert!(screen(&mut app, 100, 24).contains("use a versao"));
    press(&mut app, KeyCode::Enter);
    let out = screen(&mut app, 100, 24);
    assert!(out.contains("primeira") && !out.contains("segunda"), "{out}");
    press(&mut app, KeyCode::Char('n'));
    assert!(screen(&mut app, 100, 24).contains("segunda"));
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(inbox(&e.s.dir)[2..], ["/note --task 01-a use a versao", "/note x"]);
}
