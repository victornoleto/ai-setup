//! O painel sobre o `TestBackend`: o que aparece na tela e o que cada tecla grava na inbox.
mod common;

use std::path::Path;

use common::*;
use orq::tui::app::{App, Outcome, Tab};
use orq::tui::compose::{Composer, Kind};
use orq::tui::overview::Pane;
use orq::tui::{live, markdown, model};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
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
    assert!(out.contains("Narrador · 02-b") && out.contains("Ao vivo") && out.contains("Etapas de 02-b"), "{out}");
    // sem mensagem do narrador nem resumo: o report da tarefa
    for file in ["narrator.jsonl", "narrative.md"] {
        let _ = std::fs::remove_file(e.s.dir.join("02-b").join(file));
    }
    let mut app = App::new(&e.s.dir, false);
    let out = screen(&mut app, 120, 50);
    assert!(out.contains("sem mensagens") && out.contains("Como validar"), "{out}");
    let narrow = screen(&mut app, 70, 20);
    assert!(narrow.contains("✓ 01-a  ok") && narrow.contains("Etapas") && !narrow.contains("Narrador")); // estreita: lista e etapas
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

// --- Visão: chat do narrador e atividade ao vivo ---------------------------------------------------------------------
fn act(tool: &str, target: &str, note: &str) -> Value {
    json!({"kind": "act", "tool": tool, "target": target, "note": note, "id": target, "ts": "2026-12-22T13:20:28-03:00"})
}

fn done(target: &str) -> Value {
    json!({"kind": "done", "id": target, "ts": "2026-12-22T13:20:30-03:00"})
}

#[test]
fn comandos_viram_frase() {
    for (cmd, phrase) in [
        ("cd app && vendor/bin/phpunit tests/Unit 2>&1 | tail -20", "rodou os testes"),
        ("php artisan test --filter=X", "rodou os testes"),
        ("CI=1 npx vitest run", "rodou os testes"),
        ("make check > /tmp/check.log 2>&1; echo \"EXIT:$?\"; tail -40 /tmp/check.log", "rodou a verificação do projeto"),
        ("vendor/bin/phpstan analyse --no-progress | tail -150", "conferiu estilo e tipos"),
        ("cat phpunit.xml | head", "consultou arquivos"),
        ("git status --short", "consultou o git"),
        ("git add a.php b.php", "preparou os arquivos para o commit"),
        ("composer require laravel/fortify", "instalou dependências"),
        ("for f in a/*.php; do php -l \"$f\"; done", "conferiu a sintaxe"),
        ("php -r ' require \"vendor/autoload.php\"; '", "testou um trecho de código"),
        ("time php artisan game:simulate --rounds=9", "rodou um comando do projeto"),
        ("./estranho --senha=abc", "rodou um comando"),
    ] {
        assert_eq!(live::action(&act("Bash", cmd, "")).past, phrase, "{cmd}");
    }
    let commit = live::action(&act("Bash", "git add a && git commit -m \"Testa o motor\" -q && git log", ""));
    assert_eq!((commit.past.as_str(), commit.object.as_str()), ("fez um commit", "“Testa o motor”"));
    let heredoc = live::action(&act("Bash", "git commit -m \"$(cat <<'EOF'\nx\nEOF\n)\"", ""));
    assert_eq!((heredoc.past.as_str(), heredoc.object.as_str()), ("fez um commit", ""));
    assert_eq!(live::action(&act("Bash", "xyz", "Roda a suíte completa")).object, "Roda a suíte completa");
}

#[test]
fn atividade_agrupa_acoes_e_nunca_mostra_o_comando() {
    let say = |text: &str| json!({"kind": "say", "text": text, "ts": "2026-12-22T13:20:24-03:00"});
    let mut beats = vec![json!({"kind": "call", "call": "exec-1-131642", "ts": "2026-12-22T13:16:42-03:00"}), say("Vou **ler** o motor.")];
    for f in ["app/Engine.php", "app/Rules.php", "app/Bet.php", "app/Outcome.php", "app/Void.php"] {
        beats.extend([act("Read", f, ""), done(f)]);
    }
    beats.extend([act("Bash", "vendor/bin/phpunit --secreto", ""), json!({"kind": "fail", "id": "vendor/bin/phpunit --secreto", "ts": ""})]);
    for cmd in ["ls", "git log", "cat a", "xyz"] {
        beats.extend([act("Bash", cmd, ""), done(cmd)]);
    }
    beats.push(json!({"kind": "think", "text": "O limite precisa valer.", "ts": "2026-12-22T13:21:10-03:00"}));
    beats.push(act("Bash", "make check", ""));
    let text = plain(&live::lines(&beats, 80));
    let all = text.join("\n");
    assert!(text[0].starts_with("── Execução · ciclo 1 · 13:16:42 ─"), "{all}");
    assert!(all.contains("Vou ler o motor.") && all.contains("leu 5 arquivos: Engine.php, Rules.php, Bet.php e mais 2"), "{all}");
    assert!(all.contains("✗ rodou os testes — falhou") && all.contains("13:21:10  pensando") && all.contains("  O limite precisa valer."), "{all}");
    assert!(all.contains("  · consultou arquivos (2×), consultou o git, rodou um comando"), "{all}"); // genéricas: uma linha
    assert!(!all.contains("phpunit") && !all.contains("make check") && !all.contains("verificação"), "{all}"); // a em curso vai na última linha
    assert_eq!(live::running(&beats).map(|b| live::action(b).doing).unwrap(), "rodando a verificação do projeto");
    beats.push(done("make check"));
    assert!(live::running(&beats).is_none());
    assert!(live::lines(&beats, 24).iter().all(|l| l.width() <= 24));
}

/// Uma execução com a 01 em curso, o motor vivo e `n` mensagens no chat.
fn watching(t: &Tmp, n: usize) -> (std::rc::Rc<orq::engine::Engine>, orq::store::EngineLock) {
    let cfg = make_queue_with(&t.path, json!({}), Queue { tasks: &["01-a", "02-b"], ..Default::default() });
    let e = engine(&t.path, &cfg);
    let lock = e.s.engine_lock(&[]).unwrap();
    e.s.update_task("01-a", json!({"phase": "exec", "cycle": 1, "started": orq::store::now(), "active_since": orq::store::now()}));
    for i in 0..n {
        message(&e, &format!("m{i}"), &format!("Etapa {i}"), "done", &format!("- texto {i}"));
    }
    (e, lock)
}

fn message(e: &orq::engine::Engine, id: &str, title: &str, status: &str, text: &str) {
    let mut m = json!({"id": id, "task": "01-a", "ts": "2026-12-22T13:07:53-03:00", "title": title, "status": status, "text": text});
    if status == "done" {
        m["ended"] = json!("2026-12-22T13:12:53-03:00");
    } else {
        m["updated"] = json!("2026-12-22T13:12:55-03:00");
    }
    e.s.append_jsonl("01-a", "narrator.jsonl", m);
}

#[test]
fn visao_em_tres_colunas_no_terminal_largo() {
    let t = tmp();
    let (e, _lock) = watching(&t, 1);
    message(&e, "x", "Execução · ciclo 1", "open", "- Regras prontas.");
    e.s.append_jsonl("01-a", "live.jsonl", json!({"kind": "call", "call": "exec-1-131642"}));
    e.s.append_jsonl("01-a", "live.jsonl", json!({"kind": "say", "text": "Começo pelos tipos."}));
    e.s.append_jsonl("01-a", "live.jsonl", json!({"kind": "act", "tool": "Bash", "target": "vendor/bin/phpunit", "note": "", "id": "1"}));
    let mut app = App::new(&e.s.dir, false);
    let out = screen(&mut app, 209, 44);
    let head = out.lines().find(|l| l.contains("Tarefas")).unwrap();
    assert!(head.contains("› Tarefas") && head.contains("▶ seguindo a atual") && head.contains("Narrador · 01-a") && head.contains("Ao vivo"), "{out}");
    assert!(out.contains("✓ Etapa 0 · concluída em 5 min") && out.contains("2026-12-22 13:07:53"), "{out}");
    assert!(out.contains("▶ Execução · ciclo 1 · em andamento, pode mudar") && out.contains("atualizada 13:12:55") && out.contains("• Regras prontas."), "{out}");
    assert!(out.contains("Começo pelos tipos.") && out.contains("▶ rodando os testes · há ") && !out.contains("phpunit"), "{out}");
    assert!(out.contains("Etapas de 01-a") && out.contains("▶ executando c1"), "{out}");
    let medium = screen(&mut app, 120, 30);
    assert!(medium.contains("Narrador · 01-a") && medium.contains("Ao vivo") && medium.contains("Etapas de 01-a"), "{medium}");
    // a mensagem fecha: o mesmo id muda de estado, sem duplicar
    message(&e, "x", "Execução · ciclo 1", "done", "- Tudo pronto.");
    app.refresh();
    let out = screen(&mut app, 209, 44);
    assert!(out.contains("✓ Execução · ciclo 1 · concluída em 5 min") && !out.contains("Regras prontas") && out.contains("Tudo pronto."), "{out}");
}

#[test]
fn chat_segue_o_fim_ate_o_dono_rolar() {
    let t = tmp();
    let (e, _lock) = watching(&t, 20);
    let mut app = App::new(&e.s.dir, false);
    let out = screen(&mut app, 209, 30);
    assert!(out.contains("Etapa 19") && !out.contains("Etapa 0 "), "{out}");
    press(&mut app, KeyCode::Right);
    assert_eq!(app.pane, Pane::Chat);
    for _ in 0..3 {
        press(&mut app, KeyCode::PageUp);
    }
    let before = screen(&mut app, 209, 30);
    assert!(before.contains("› Narrador · 01-a") && before.contains("⏸ parado") && !before.contains("Etapa 19"), "{before}");
    let first = |out: &str| out.lines().find_map(|l| l.split("Etapa ").nth(1).map(|r| r[..2].to_string()));
    message(&e, "nova", "Etapa nova", "done", "- chegou");
    message(&e, "nova2", "Etapa outra", "done", "- chegou");
    app.refresh();
    let after = screen(&mut app, 209, 30);
    assert!(after.contains("↓ 2 novas · f segue") && !after.contains("Etapa nova"), "{after}");
    assert_eq!(first(&before), first(&after)); // o texto na tela não andou
    press(&mut app, KeyCode::Char('f'));
    let end = screen(&mut app, 209, 30);
    assert!(end.contains("Etapa outra") && end.contains("Narrador · 01-a  ▶ seguindo"), "{end}");
}

#[test]
fn selecao_acompanha_a_tarefa_em_curso_ate_o_dono_escolher() {
    let t = tmp();
    let (e, _lock) = watching(&t, 0);
    let mut app = App::new(&e.s.dir, false);
    let next = |app: &mut App| {
        e.s.update_task("01-a", json!({"phase": "done", "result": "ok"}));
        e.s.update_task("02-b", json!({"phase": "plan", "started": 1}));
        app.refresh();
    };
    assert_eq!(app.task_id().as_deref(), Some("01-a"));
    // em outra aba, quem lê não é levado
    press(&mut app, KeyCode::Char('t'));
    next(&mut app);
    assert_eq!(app.task_id().as_deref(), Some("01-a"));
    press(&mut app, KeyCode::Char('v'));
    app.refresh();
    assert_eq!(app.task_id().as_deref(), Some("02-b"));
    press(&mut app, KeyCode::Up);
    app.refresh();
    assert_eq!(app.task_id().as_deref(), Some("01-a"));
    assert!(screen(&mut app, 209, 30).contains("⏸ fixa · f segue"));
    press(&mut app, KeyCode::Char('f'));
    assert_eq!(app.task_id().as_deref(), Some("02-b"));
}

/// Mensagem aberta de um motor que caiu, e execução de antes do chat.
#[test]
fn chat_de_motor_parado_e_de_execucao_antiga() {
    let t = tmp();
    let (e, lock) = watching(&t, 0);
    message(&e, "x", "Execução · ciclo 1", "open", "- a");
    message(&e, "y", "Execução · ciclo 1", "open", "- b");
    let out = screen(&mut App::new(&e.s.dir, false), 209, 30);
    assert!(out.contains("▶ executando · há") && !out.contains("pensando"), "{out}"); // sem atividade gravada: só a fase
    assert!(out.matches("⏸ Execução · ciclo 1 · interrompida").count() == 1 && out.contains("em andamento, pode mudar"), "{out}");
    drop(lock);
    // um `git` de outro teste, entre o fork e o exec, segura a trava herdada por um instante
    while e.s.engine_alive() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let out = screen(&mut App::new(&e.s.dir, false), 209, 30);
    assert!(out.matches("interrompida").count() == 2 && out.contains("motor parado"), "{out}");
    std::fs::remove_file(e.s.dir.join("01-a/narrator.jsonl")).unwrap();
    std::fs::write(e.s.dir.join("01-a/narrative.md"), "### Feito\n- antigo\n").unwrap();
    let out = screen(&mut App::new(&e.s.dir, false), 209, 30);
    assert!(out.contains("✓ Resumo · definitiva") && out.contains("• antigo") && out.contains("aba Stream"), "{out}");
}

#[test]
fn etapas_na_coluna_estreita_mostram_as_mais_recentes() {
    let calls = json!({"tasks": {"01-a": {"phase": "exec", "cycle": 9, "active_since": 1000.0}}});
    let events: Vec<Value> = (1..=8).map(|c| json!({"type": "step", "task": "01-a", "role": "executor", "call": format!("exec-{c}-101010"),
        "started": "2026-12-22T13:00:00-03:00", "duration_s": 60.0, "ok": true, "ts": "2026-12-22T13:01:00-03:00"})).collect();
    let rows = model::task_steps(Path::new("/nada"), &calls, &events, "01-a", 1120.0, &mut model::SplitCache::new());
    let text: Vec<String> = model::steps_compact(&rows, 50, 6).into_iter().map(|l| l.0).collect();
    assert_eq!(text.len(), 6, "{text:#?}");
    assert!(text[0].starts_with("ativo 10 min") && text[1] == "  +5 anteriores" && text[5].starts_with("▶ executando c9") && text[5].contains("00:02:00"), "{text:#?}");
    assert!(text.iter().all(|l| l.chars().count() <= 50), "{text:#?}");
}

// --- mouse -----------------------------------------------------------------------------------------------------------
/// Aponta para o texto `what` na tela e manda o evento ali.
fn mouse(app: &mut App, size: (u16, u16), what: &str, kind: MouseEventKind) {
    let out = screen(app, size.0, size.1);
    let (row, line) = out.lines().enumerate().find(|(_, l)| l.contains(what)).unwrap_or_else(|| panic!("'{what}' não está na tela:\n{out}"));
    let column = line[..line.find(what).unwrap()].chars().count() as u16;
    app.on_mouse(MouseEvent { kind, column, row: row as u16, modifiers: KeyModifiers::NONE });
}

const CLICK: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
const WIDE: (u16, u16) = (209, 30);

#[test]
fn clique_escolhe_aba_secao_tarefa_e_evento() {
    let t = tmp();
    let e = finished(&t);
    let mut app = App::new(&e.s.dir, false);
    mouse(&mut app, WIDE, "01-a  ok", CLICK);
    assert!(app.task_id().as_deref() == Some("01-a") && app.tab == Tab::Overview);
    mouse(&mut app, WIDE, "01-a  ok", CLICK); // de novo na mesma: abre
    assert_eq!(app.tab, Tab::Task);
    mouse(&mut app, WIDE, "Etapas", CLICK);
    assert!(app.section == 3 && screen(&mut app, 209, 30).contains("fluxo: plano"));
    mouse(&mut app, WIDE, "Linha do tempo", CLICK);
    assert_eq!(app.tab, Tab::Timeline);
    mouse(&mut app, WIDE, "01-a começou", CLICK);
    assert!(!screen(&mut app, 209, 30).contains("Detalhe"));
    mouse(&mut app, WIDE, "01-a começou", CLICK);
    assert!(screen(&mut app, 209, 30).contains("Detalhe"));
    mouse(&mut app, WIDE, "Stream", CLICK); // com janela aberta, o clique não atravessa
    assert_eq!(app.tab, Tab::Timeline);
    press(&mut app, KeyCode::Esc);
    mouse(&mut app, WIDE, "Visão", CLICK);
    mouse(&mut app, WIDE, "Ao vivo", CLICK);
    assert!(app.tab == Tab::Overview && app.pane == Pane::Live);
    assert!(app.mouse && matches!(press(&mut app, KeyCode::Char('m')), Outcome::Continue) && !app.mouse);
}

#[test]
fn roda_rola_o_painel_sob_o_cursor() {
    let t = tmp();
    let (e, _lock) = watching(&t, 20);
    let mut app = App::new(&e.s.dir, false);
    for _ in 0..4 {
        mouse(&mut app, WIDE, "Etapa ", MouseEventKind::ScrollUp);
    }
    let out = screen(&mut app, 209, 30);
    assert!(app.pane == Pane::Tasks && !out.contains("Etapa 19") && out.contains("⏸ parado · f segue"), "{out}"); // sem mudar o foco
    message(&e, "nova", "Etapa nova", "done", "- chegou");
    app.refresh();
    mouse(&mut app, WIDE, "↓ 1 nova", CLICK);
    assert!(screen(&mut app, 209, 30).contains("Etapa nova"));
    mouse(&mut app, WIDE, "› ▶ 01-a", MouseEventKind::ScrollDown);
    assert_eq!(app.task_id().as_deref(), Some("02-b"));
    mouse(&mut app, WIDE, "Etapas de", MouseEventKind::Moved); // movimento não faz nada
    assert_eq!(app.task_id().as_deref(), Some("02-b"));
}

/// Um clique à toa não responde à fila: marca a opção, e só o enter envia.
#[test]
fn clique_na_opcao_so_responde_com_enter() {
    let t = tmp();
    let e = engine(&t.path, &make_queue(&t.path, json!({})));
    let ask = |id: &str| e.s.set_top("open_ask", json!({"id": id, "task": "01-a", "kind": "failed", "question": "Refazer ou pular?", "diagnosis": "Falhou.",
        "recommended": "retry", "opened": orq::store::now(), "options": [{"id": "retry", "label": "Refazer"}, {"id": "skip", "label": "Pular"}]}));
    ask("ab12cd34");
    let mut app = App::new(&e.s.dir, false);
    mouse(&mut app, WIDE, "Pular", CLICK);
    let out = screen(&mut app, 209, 30);
    assert!(out.contains("› 2  Pular") && out.contains("enter confirma a opção 2 · esc desiste"), "{out}");
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Enter); // sem opção marcada, o enter volta a ser o da aba
    assert!(!e.s.inbox_path.exists() && app.tab == Tab::Task);
    mouse(&mut app, WIDE, "Pular", CLICK);
    ask("outra"); // a pergunta mudou depois do clique
    app.refresh();
    press(&mut app, KeyCode::Enter);
    assert!(!e.s.inbox_path.exists());
    mouse(&mut app, WIDE, "Pular", CLICK);
    press(&mut app, KeyCode::Enter);
    assert_eq!(inbox(&e.s.dir), ["/answer outra 2"]);
}
