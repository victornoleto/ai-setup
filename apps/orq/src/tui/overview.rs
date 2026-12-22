//! A Visão: tarefas e etapas à esquerda, o chat do narrador no meio, a atividade ao vivo à direita. Tudo fala da
//! mesma tarefa, a escolhida, que acompanha a tarefa em curso até o dono escolher outra.
use chrono::{DateTime, Local};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use serde_json::{Value, json};

use super::app::{App, Hit, MEASURE, SPINNER, Tab, bold, clip, dim, glyph_style, weight_style, weighted};
use super::markdown::{self, wrap_plain};
use super::model::{self, Weight};
use super::live;
use crate::journal::epoch;
use crate::store::now;
use crate::val::{g, st, truthy};
use crate::view::{self, Tail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Tasks,
    Chat,
    Live,
}

/// Registros guardados da atividade: o bastante para rolar, sem redesenhar horas de execução.
const KEEP: usize = 1500;

/// Um texto que segue o fim. Quem rola para cima fica onde está, e o painel conta o que chegou.
#[derive(Default)]
pub struct Follow {
    /// Linhas atrás do fim; 0 segue.
    back: usize,
    len: usize,
    width: usize,
    /// Itens (mensagens, registros) que já existiam quando o dono parou de seguir.
    items: usize,
}

impl Follow {
    pub fn scroll(&mut self, delta: isize) {
        self.back = (self.back as isize).saturating_sub(delta).max(0) as usize; // o desenho limita ao começo
    }

    /// → a janela visível e quantos itens novos ficaram abaixo dela.
    fn window(&mut self, len: usize, width: usize, height: usize, items: usize) -> (usize, usize) {
        if self.back > 0 && self.width == width {
            self.back += len.saturating_sub(self.len); // parado: o texto na tela não anda
        }
        (self.len, self.width) = (len, width);
        let max = len.saturating_sub(height);
        self.back = self.back.min(max);
        if self.back == 0 {
            self.items = items;
        }
        (max - self.back, items.saturating_sub(self.items))
    }
}

type Drawn = Option<((usize, usize), Vec<Line<'static>>)>;

/// O que a Visão lê da tarefa escolhida.
pub struct Feed {
    /// (tarefa, tentativa): `--retry` troca a pasta, e a leitura recomeça.
    key: (String, usize),
    chat_tail: Tail,
    live_tail: Tail,
    pub messages: Vec<Value>,
    pub beats: Vec<Value>,
    /// Registros já lidos: muda a cada novidade (chave do que já foi desenhado).
    chat_seen: usize,
    live_seen: usize,
    chat_drawn: Drawn,
    live_drawn: Drawn,
    pub chat: Follow,
    pub live: Follow,
}

impl App {
    pub(super) fn read_feed(&mut self) {
        let Some(id) = self.task_id() else {
            self.feed = None;
            return;
        };
        let retries = self.events.iter().filter(|e| st(e, "kind") == "retry" && st(e, "task") == id).count();
        let key = (id, retries);
        if self.feed.as_ref().is_none_or(|f| f.key != key) {
            let dir = self.store.dir.join(&key.0);
            self.feed = Some(Feed {
                key, chat_tail: Tail::new(dir.join("narrator.jsonl")), live_tail: Tail::new(dir.join("live.jsonl")),
                messages: Vec::new(), beats: Vec::new(), chat_seen: 0, live_seen: 0, chat_drawn: None, live_drawn: None,
                chat: Follow::default(), live: Follow::default(),
            });
        }
        let Some(feed) = self.feed.as_mut() else { return };
        let parse = |tail: &mut Tail| tail.read().iter().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect::<Vec<_>>();
        let fresh = parse(&mut feed.chat_tail);
        if !fresh.is_empty() {
            feed.chat_seen += fresh.len();
            feed.messages.extend(fresh);
            feed.messages = live::fold_messages(&feed.messages);
        }
        let fresh = parse(&mut feed.live_tail);
        feed.live_seen += fresh.len();
        feed.beats.extend(fresh);
        if feed.beats.len() > KEEP + 500 {
            feed.beats.drain(..feed.beats.len() - KEEP);
        }
    }

    pub(super) fn focus_next(&mut self, delta: isize) {
        const ALL: [Pane; 3] = [Pane::Tasks, Pane::Chat, Pane::Live];
        let at = ALL.iter().position(|p| *p == self.pane).unwrap_or(0) as isize;
        self.pane = ALL[(at + delta).rem_euclid(3) as usize];
    }

    pub(super) fn follow_all(&mut self) {
        self.follow_task = true;
        if let Some(feed) = self.feed.as_mut() {
            (feed.chat, feed.live) = (Follow::default(), Follow::default());
        }
    }

    pub(super) fn overview(&mut self, f: &mut Frame, area: Rect) {
        if area.width < 100 {
            self.pane = Pane::Tasks;
            return self.tasks_and_steps(f, area);
        }
        let divided = |f: &mut Frame, area: Rect| {
            let block = Block::new().borders(Borders::LEFT).border_style(dim());
            let inner = block.inner(area);
            f.render_widget(block, area);
            Rect { x: inner.x + 1, width: inner.width.saturating_sub(1), ..inner }
        };
        if area.width >= 150 {
            let left = (area.width / 4).clamp(44, 60);
            let [left, chat, live] = Layout::horizontal([Constraint::Length(left), Constraint::Fill(1), Constraint::Fill(1)]).areas(area);
            self.tasks_and_steps(f, left);
            let (chat, live) = (divided(f, chat), divided(f, live));
            self.chat(f, chat);
            self.live(f, live);
        } else {
            let [left, right] = Layout::horizontal([Constraint::Length(44), Constraint::Min(0)]).areas(area);
            self.tasks_and_steps(f, left);
            let right = divided(f, right);
            let [chat, live] = Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).areas(right);
            self.chat(f, chat);
            self.live(f, live);
        }
    }

    /// Título de um painel; o que recebe as setas leva `›` e negrito.
    fn title(&self, f: &mut Frame, area: Rect, pane: Pane, text: &str, note: &str) {
        let on = self.pane == pane;
        let head = format!("{}{text}", if on { "› " } else { "  " });
        let room = (area.width as usize).saturating_sub(note.chars().count() + 2);
        let head = clip(&head, room);
        let line = Line::from(vec![Span::styled(head, if on { bold() } else { Style::new() }), Span::styled(format!("  {note}"), dim())]);
        let head = line.spans[0].width() as u16;
        f.render_widget(line, Rect { height: 1, ..area });
        self.hit(area, Hit::Pane(pane));
        if note.contains("f segue") && pane != Pane::Tasks {
            self.hit(Rect { x: area.x + head, height: 1, width: area.width.saturating_sub(head), ..area }, Hit::Follow(pane));
        }
    }

    fn tasks_and_steps(&mut self, f: &mut Frame, area: Rect) {
        let note = if self.follow_task { "▶ seguindo a atual" } else { "⏸ fixa · f segue" };
        self.title(f, area, Pane::Tasks, "Tarefas", note);
        let body = Rect { y: area.y + 1, height: area.height.saturating_sub(1), ..area };
        let wanted = (self.rows.len().max(1) * 2) as u16;
        let list = wanted.min(body.height.div_ceil(2));
        self.task_list(f, Rect { height: list, ..body });
        let steps = Rect { y: body.y + list + 1, height: body.height.saturating_sub(list + 1), ..body };
        let Some(id) = self.task_id().filter(|_| steps.height >= 3) else { return };
        let rule = format!("─ Etapas de {id} ");
        let fill = "─".repeat((steps.width as usize).saturating_sub(rule.chars().count() + 1));
        f.render_widget(Line::styled(clip(&format!("{rule}{fill}"), steps.width as usize), dim()), Rect { height: 1, ..steps });
        let rows = model::task_steps(&self.store.dir, &self.state, &self.events, &id, now(), &mut self.splits);
        let lines = model::steps_compact(&rows, steps.width.saturating_sub(1) as usize, steps.height.saturating_sub(1) as usize);
        // já na largura certa: a quebra de linha tiraria o recuo que alinha as colunas
        let lines: Vec<Line> = lines.into_iter().map(|(text, weight)| Line::styled(text, weight_style(&weight))).collect();
        f.render_widget(Paragraph::new(lines), Rect { y: steps.y + 1, height: steps.height - 1, ..steps });
    }

    /// Estado de uma mensagem, sempre com símbolo e palavra. Aberta sem motor, ou com outra depois dela: o motor caiu.
    fn message_state(&self, message: &Value, last: bool) -> (&'static str, String) {
        let took = view::fmt_dur(Some(epoch(st(message, "ended")) - epoch(st(message, "ts"))));
        match st(message, "status") {
            "open" if self.alive && last => ("▶", "em andamento, pode mudar".into()),
            "open" => ("⏸", "interrompida".into()),
            "closing" if self.alive => ("✎", "escrevendo o fechamento".into()),
            _ if g(message, "ended").is_null() => ("✓", "definitiva".into()),
            _ => ("✓", format!("concluída em {took}")),
        }
    }

    fn message_lines(&self, message: &Value, last: bool, width: usize) -> Vec<Line<'static>> {
        let (glyph, state) = self.message_state(message, last);
        let stamp = |key: &str| st(message, key).get(..19).unwrap_or("").replace('T', " ");
        let mut out = vec![Line::from(vec![
            Span::styled(format!("{glyph} "), glyph_style(glyph)),
            Span::styled(clip(st(message, "title"), width.saturating_sub(state.chars().count() + 5)), bold()),
            Span::styled(format!(" · {state}"), if glyph == "▶" { glyph_style(glyph) } else { dim() }),
        ])];
        let updated = stamp("updated");
        let updated = if updated.is_empty() || updated == stamp("ts") { String::new() } else { format!(" · atualizada {}", updated.get(11..).unwrap_or("")) };
        out.push(Line::styled(clip(&format!("  {}{updated}", stamp("ts")), width), dim()));
        let text = st(message, "text");
        if text.is_empty() {
            out.extend(weighted(vec![("Ainda sem texto: o narrador escreve durante a etapa e no fim dela.".into(), Weight::Faint)], width.saturating_sub(2).max(1)));
            out[2..].iter_mut().for_each(|line| line.spans.insert(0, Span::raw("  ")));
        }
        for mut line in markdown::render(text, width.saturating_sub(2).max(1)) {
            line.spans.insert(0, Span::raw("  "));
            out.push(line);
        }
        out.push(Line::default());
        out
    }

    fn chat(&mut self, f: &mut Frame, area: Rect) {
        let Some(row) = self.rows.get(self.selected).cloned() else { return };
        let width = (area.width.saturating_sub(2) as usize).min(MEASURE);
        let body = Rect { y: area.y + 2, height: area.height.saturating_sub(2), ..area };
        let Some(mut feed) = self.feed.take() else { return };
        // tarefa terminada ou em curso numa execução de antes do chat: o último resumo vira uma mensagem
        let old = self.store.dir.join(&row.id).join("narrative.md");
        if feed.messages.is_empty()
            && let (Ok(text), Ok(at)) = (std::fs::read_to_string(&old), std::fs::metadata(&old).and_then(|m| m.modified()))
        {
            let at = DateTime::<Local>::from(at).format("%Y-%m-%dT%H:%M:%S").to_string();
            let message = json!({"title": "Resumo", "status": "done", "ts": at, "text": text});
            let lines = self.message_lines(&message, true, width);
            self.follow_pane(f, area, body, Pane::Chat, &format!("Narrador · {}", row.id), &mut feed.chat, &lines, 1);
        } else if feed.messages.is_empty() {
            self.title(f, area, Pane::Chat, &format!("Narrador · {}", row.id), "sem mensagens");
            let lines = self.summary(&row.id, width);
            self.paint(f, body, lines, (Tab::Overview, 0));
        } else {
            // o estado do motor muda o texto das mensagens abertas
            let key = (feed.chat_seen * 2 + usize::from(self.alive), width);
            if feed.chat_drawn.as_ref().is_none_or(|(k, _)| *k != key) {
                let last = feed.messages.len() - 1;
                let newest = feed.messages.iter().rposition(|m| !g(m, "ended").is_null() || st(m, "status") == "open").unwrap_or(last);
                let lines = feed.messages.iter().enumerate().flat_map(|(i, m)| self.message_lines(m, i >= newest, width)).collect();
                feed.chat_drawn = Some((key, lines));
            }
            let lines = feed.chat_drawn.take().unwrap_or_default();
            let items = feed.messages.len();
            self.follow_pane(f, area, body, Pane::Chat, &format!("Narrador · {}", row.id), &mut feed.chat, &lines.1, items);
            feed.chat_drawn = Some(lines);
        }
        self.feed = Some(feed);
    }

    #[allow(clippy::too_many_arguments)]
    fn follow_pane(&self, f: &mut Frame, area: Rect, body: Rect, pane: Pane, title: &str, follow: &mut Follow, lines: &[Line<'static>], items: usize) {
        let height = body.height as usize;
        let (from, fresh) = follow.window(lines.len(), body.width as usize, height, items);
        let note = match (follow.back, fresh) {
            (0, _) => "▶ seguindo".to_string(),
            (_, 0) => "⏸ parado · f segue".to_string(),
            (_, 1) => "↓ 1 nova · f segue".to_string(),
            (_, n) => format!("↓ {n} novas · f segue"),
        };
        self.title(f, area, pane, title, &note);
        f.render_widget(Paragraph::new(lines[from..(from + height).min(lines.len())].to_vec()), body);
    }

    /// A última linha da coluna: o que está acontecendo agora e há quanto tempo.
    fn doing(&self, id: &str, beats: &[Value]) -> Option<(&'static str, String)> {
        let t = g(g(&self.state, "tasks"), id);
        let phase = st(t, "phase");
        if truthy(g(t, "result")) || phase.is_empty() || phase == "done" {
            return None;
        }
        if st(g(&self.state, "open_ask"), "task") == id {
            return Some(("⏸", "esperando a sua resposta".into()));
        }
        if !self.alive {
            return Some(("■", "motor parado: orq resume continua".into()));
        }
        if self.paused() {
            return Some(("⏸", "pausado: p continua".into()));
        }
        let since = |ts: f64| view::fmt_dur(Some((now() - ts).max(0.0)));
        let started = g(t, "active_since").as_f64().filter(|s| *s > 0.0);
        if phase.contains("questions") || phase.contains("verify") || started.is_none() || beats.is_empty() {
            return Some(("▶", format!("{}{}", view::phase_label(phase), started.map_or(String::new(), |s| format!(" · há {}", since(s))))));
        }
        let what = match live::running(beats).map(live::action) {
            Some(p) if p.past.is_empty() => p.object,
            Some(p) => format!("{} {}", p.doing, p.object).trim().to_string(),
            None => "pensando".into(),
        };
        let last = beats.last().map_or(started.unwrap_or(0.0), |b| epoch(st(b, "ts")));
        Some(("▶", format!("{what} · há {}", since(last))))
    }

    fn live(&mut self, f: &mut Frame, area: Rect) {
        let Some(row) = self.rows.get(self.selected).cloned() else { return };
        let Some(mut feed) = self.feed.take() else { return };
        let width = (area.width.saturating_sub(2) as usize).min(MEASURE);
        let doing = self.doing(&row.id, &feed.beats);
        let foot = doing.map_or(Vec::new(), |(glyph, text)| {
            let icon = if glyph == "▶" && self.motion { SPINNER[(self.started.elapsed().as_millis() / 100) as usize % SPINNER.len()] } else { glyph };
            wrap_plain(&text, width.saturating_sub(2).max(1)).into_iter().take(2).enumerate()
                .map(|(n, row)| Line::styled(format!("{} {row}", if n == 0 { icon } else { " " }), glyph_style(glyph))).collect()
        });
        let gap = foot.len() as u16 + u16::from(!foot.is_empty());
        let body = Rect { y: area.y + 2, height: area.height.saturating_sub(2 + gap), ..area };
        if feed.beats.is_empty() {
            self.title(f, area, Pane::Live, "Ao vivo", "");
            let text = if row.glyph == "·" {
                "A tarefa ainda não começou: aqui aparece o que o agente fala, pensa e faz."
            } else {
                "Esta tarefa não tem atividade gravada (execução de uma versão anterior). A saída técnica está na aba Stream (s)."
            };
            f.render_widget(Paragraph::new(weighted(vec![(text.into(), Weight::Faint)], width)), body);
        } else {
            let key = (feed.live_seen, width);
            if feed.live_drawn.as_ref().is_none_or(|(k, _)| *k != key) {
                feed.live_drawn = Some((key, live::lines(&feed.beats, width)));
            }
            let lines = feed.live_drawn.take().unwrap_or_default();
            let seen = feed.live_seen;
            self.follow_pane(f, area, body, Pane::Live, "Ao vivo", &mut feed.live, &lines.1, seen);
            feed.live_drawn = Some(lines);
        }
        if !foot.is_empty() {
            f.render_widget(Paragraph::new(foot), Rect { y: body.y + body.height + 1, height: gap - 1, ..area });
        }
        self.feed = Some(feed);
    }
}
