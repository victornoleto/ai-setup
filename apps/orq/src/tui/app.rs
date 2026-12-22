//! A tela: cabeçalho fixo, faixa da pergunta aberta e cinco abas. O que não precisa estar sempre à vista (stream,
//! linha do tempo, journal) mora na própria aba. Estado sempre com símbolo e palavra, nunca só cor.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use ratatui::Frame;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Alignment, Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState};
use serde_json::{Value, json};
use unicode_width::UnicodeWidthStr;

use super::compose::{Composer, Done};
use super::markdown::{self, ACCENT, wrap_plain};
use super::model::{self, SplitCache, Weight};
use super::overview::{Feed, Pane};
use crate::journal::{current_events, epoch, event_line, section};
use crate::store::{RunStore, now, queue_label, write_atomic};
use crate::val::{g, num, st, truthy};
use crate::view::{self, Diff, Tail, TaskRow};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Overview,
    Task,
    Stream,
    Timeline,
    Journal,
}

const TABS: [(Tab, &str, char); 5] =
    [(Tab::Overview, "Visão", 'v'), (Tab::Task, "Tarefa", 't'), (Tab::Stream, "Stream", 's'), (Tab::Timeline, "Linha do tempo", 'l'), (Tab::Journal, "Journal", 'j')];
pub const SECTIONS: [&str; 5] = ["Resumo", "Plano", "Decisões", "Etapas", "Diff"];
/// Largura máxima do texto corrido: linha mais longa que isso cansa a leitura.
pub(super) const MEASURE: usize = 96;
pub(super) const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const KEYS: &[(&str, &str)] = &[
    ("tab · shift+tab", "troca de aba (ou a letra sublinhada: v t s l j)"),
    ("↑ ↓ · pgup pgdn · home end", "escolhe a tarefa ou o evento; rola o texto do painel escolhido"),
    ("enter", "abre a tarefa (Visão) ou o detalhe do evento (Linha do tempo)"),
    ("← →", "Visão: escolhe o painel (tarefas, narrador, ao vivo); Tarefa: troca a seção"),
    ("[ ]", "tarefa anterior e próxima, em qualquer aba"),
    ("1–9", "responde a pergunta aberta com a opção do número"),
    ("i", "instrução: nota, nova tarefa, plano, pular, pausar, operador"),
    ("n", "pede ao narrador uma mensagem agora"),
    ("e", "abre no $EDITOR a tarefa pendente (em Plano: o rascunho)"),
    ("p", "pausa ou continua a execução"),
    ("f", "volta a seguir: a tarefa atual e o fim do texto"),
    ("a", "stream: tudo ou só a tarefa escolhida"),
    ("mouse", "roda rola o que está sob o cursor; clique escolhe, e de novo no mesmo item abre"),
    ("m", "liga ou desliga o mouse; ligado, shift + arrastar seleciona texto"),
    ("q · ctrl+c", "fecha o painel; a execução segue em segundo plano"),
];

enum Overlay {
    Help,
    Detail { ev: usize, scroll: usize },
    Confirm { reply: String, commands: Vec<String> },
    Compose(Box<Composer>),
}

pub struct EditJob {
    pub path: PathBuf,
    pub task: String,
    pub plan: bool,
}

pub enum Outcome {
    Continue,
    Quit,
    Edit(EditJob),
}

/// O que o clique encontra em cada área da tela. Refeito a cada desenho; vence a última que contém o ponto.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Hit {
    Tab(Tab),
    Section(usize),
    Task(usize),
    Event(usize),
    Pane(Pane),
    /// O aviso de que o painel parou de seguir o fim.
    Follow(Pane),
    /// (pergunta, número da opção)
    Option(String, usize),
}

/// Linhas por passo da roda.
const WHEEL: isize = 3;

type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

pub(super) fn dim() -> Style {
    Style::new().add_modifier(Modifier::DIM)
}

pub(super) fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

/// A cor só reforça: o símbolo e a palavra ao lado já dizem o estado.
pub(super) fn glyph_style(glyph: &str) -> Style {
    match glyph {
        "✓" => Style::new().fg(Color::Green),
        "✗" => Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
        "▶" => Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        "⏸" => Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        _ => dim(),
    }
}

pub(super) fn weight_style(weight: &Weight) -> Style {
    match weight {
        Weight::Strong => bold(),
        Weight::Normal => Style::new(),
        Weight::Faint => dim(),
    }
}

pub(super) fn weighted(lines: Vec<(String, Weight)>, width: usize) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for (text, weight) in lines {
        let style = weight_style(&weight);
        out.extend(wrap_plain(&text, width).into_iter().map(|row| Line::styled(row, style)));
    }
    out
}

pub(super) fn clip(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        if out.width() + 2 > width {
            break;
        }
        out.push(c);
    }
    out + "…"
}

fn centered(screen: Rect, width: u16, height: u16) -> Rect {
    let (width, height) = (width.min(screen.width), height.min(screen.height));
    Rect { x: screen.x + (screen.width - width) / 2, y: screen.y + (screen.height - height) / 2, width, height }
}

pub struct App {
    pub store: RunStore,
    pub(super) events: Arc<Vec<Value>>,
    pub(super) state: Value,
    pub rows: Vec<TaskRow>,
    pub(super) alive: bool,
    pub tab: Tab,
    pub section: usize,
    pub selected: usize,
    /// A escolha acompanha a tarefa em curso até o dono mexer nela.
    pub(super) follow_task: bool,
    /// O painel da Visão que recebe as setas.
    pub pane: Pane,
    pub(super) feed: Option<Feed>,
    seen: usize,
    /// (índice do evento, linha) de cada evento que aparece na linha do tempo.
    timeline: Vec<(usize, String)>,
    timeline_at: usize,
    stream: Vec<String>,
    stream_tail: Tail,
    activity: Option<(String, Tail, Vec<String>)>,
    /// Linhas atrás do fim do stream; 0 segue o fim.
    stream_back: usize,
    task_only: bool,
    scrolls: HashMap<(Tab, usize), usize>,
    overlay: Option<Overlay>,
    toast: Option<(String, Instant)>,
    pending_ops: HashSet<String>,
    /// Propostas do operador (resposta, comandos) à espera de a janela aberta fechar, em ordem.
    proposals: VecDeque<(String, Vec<String>)>,
    diffs: HashMap<String, (f64, bool, Option<Diff>)>,
    docs: HashMap<PathBuf, (Stamp, usize, Vec<Line<'static>>)>,
    pub(super) splits: SplitCache,
    pub(super) motion: bool,
    /// Captura do mouse, ligada e desligada com `m`.
    pub mouse: bool,
    pub(super) hits: RefCell<Vec<(Rect, Hit)>>,
    /// Opção da pergunta aberta escolhida por clique: só vale com enter, para um clique à toa não responder à fila.
    armed: Option<(String, usize)>,
    pub(super) started: Instant,
}

impl App {
    pub fn new(run_dir: &Path, motion: bool) -> App {
        let store = RunStore::new(run_dir);
        let stream_tail = Tail::new(store.stream_path.clone());
        let mut app = App {
            store,
            events: Arc::new(Vec::new()),
            state: Value::Null,
            rows: Vec::new(),
            alive: false,
            tab: Tab::Overview,
            section: 0,
            selected: 0,
            follow_task: true,
            pane: Pane::Tasks,
            feed: None,
            seen: 0,
            timeline: Vec::new(),
            timeline_at: 0,
            stream: Vec::new(),
            stream_tail,
            activity: None,
            stream_back: 0,
            task_only: false,
            scrolls: HashMap::new(),
            overlay: None,
            toast: None,
            pending_ops: HashSet::new(),
            proposals: VecDeque::new(),
            diffs: HashMap::new(),
            docs: HashMap::new(),
            splits: SplitCache::new(),
            motion,
            mouse: true,
            hits: RefCell::new(Vec::new()),
            armed: None,
            started: Instant::now(),
        };
        app.refresh();
        app
    }

    // --- dados ------------------------------------------------------------------------------------------------------
    pub fn refresh(&mut self) {
        self.state = self.store.state();
        self.alive = self.store.engine_alive();
        self.events = self.store.events();
        let following = self.timeline_at + 1 >= self.timeline.len();
        for i in self.seen..self.events.len() {
            let e = &self.events[i];
            if st(e, "type") == "operator" && self.pending_ops.remove(st(e, "id")) {
                let commands = g(e, "commands").as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect();
                self.proposals.push_back((st(e, "reply").to_string(), commands));
            }
            if let Some(line) = view::timeline_line(e) {
                self.timeline.push((i, line));
            }
        }
        self.seen = self.events.len();
        self.next_proposal();
        if following {
            self.timeline_at = self.timeline.len().saturating_sub(1);
        }
        self.rows = view::task_rows(&self.state, &self.events, None);
        self.add_diffs();
        // só na Visão: quem lê o plano de uma tarefa em outra aba não é levado para a seguinte
        if self.follow_task && self.tab == Tab::Overview && !self.rows.is_empty() {
            let running = self.rows.iter().position(|r| r.glyph == "▶" || r.glyph == "⏸");
            // sem nenhuma em curso, a primeira que ainda não terminou; tudo terminado, a última
            self.selected = running.or_else(|| self.rows.iter().position(|r| r.glyph == "·")).unwrap_or(self.rows.len() - 1);
        }
        self.selected = self.selected.min(self.rows.len().saturating_sub(1));
        let fresh = self.stream_tail.read();
        if self.stream_back > 0 {
            self.stream_back += fresh.len(); // parado: o texto na tela não anda
        }
        self.stream.extend(fresh);
        if self.stream.len() > 6000 {
            self.stream.drain(..1000);
        }
        self.read_activity();
        self.read_feed();
    }

    /// +/- de código na linha da tarefa. Terminada: calcula uma vez; em curso (git ao vivo): a cada 5 s.
    fn add_diffs(&mut self) {
        let at = now();
        for row in &mut self.rows {
            if row.glyph == "·" {
                continue;
            }
            let done = matches!(row.glyph.as_str(), "✓" | "✗" | "⊘");
            let fresh = self.diffs.get(&row.id).is_some_and(|(when, was_done, _)| if done { *was_done } else { at - when < 5.0 });
            if !fresh {
                self.diffs.insert(row.id.clone(), (at, done, view::task_diff(&self.state, &self.events, &row.id)));
            }
            if let Some((_, _, Some(diff))) = self.diffs.get(&row.id)
                && diff.nfiles > 0
            {
                row.extra += &format!("{}{}", if row.extra.is_empty() { "" } else { " · " }, diff.summary());
            }
        }
    }

    fn read_activity(&mut self) {
        let Some(id) = self.task_id().filter(|_| self.task_only) else {
            self.activity = None;
            return;
        };
        if self.activity.as_ref().is_none_or(|(task, _, _)| *task != id) {
            self.activity = Some((id.clone(), Tail::new(self.store.dir.join(&id).join("activity.log")), Vec::new()));
        }
        if let Some((_, tail, lines)) = self.activity.as_mut() {
            for raw in tail.read() {
                let mut parts = raw.splitn(3, '\t');
                let (ts, _, text) = (parts.next().unwrap_or(""), parts.next(), parts.next().unwrap_or(""));
                lines.push(format!("{} {}", ts.get(11..19).unwrap_or(""), text.trim()));
            }
        }
    }

    pub fn task_id(&self) -> Option<String> {
        self.rows.get(self.selected).map(|r| r.id.clone())
    }

    fn ask(&self) -> Option<&Value> {
        let ended = current_events(&self.events).iter().any(|e| st(e, "type") == "run_end");
        Some(g(&self.state, "open_ask")).filter(|a| truthy(a) && !ended)
    }

    pub(super) fn paused(&self) -> bool {
        view::paused(&current_events(&self.events))
    }

    fn doc(&mut self, path: &Path, width: usize) -> Option<Vec<Line<'static>>> {
        let current = stamp(path)?;
        if let Some((at, w, lines)) = self.docs.get(path)
            && *at == Some(current)
            && *w == width
        {
            return Some(lines.clone());
        }
        let text = std::fs::read_to_string(path).ok().filter(|t| !t.trim().is_empty())?;
        let lines = markdown::render(&text, width);
        self.docs.insert(path.to_path_buf(), (Some(current), width, lines.clone()));
        Some(lines)
    }

    // --- ações ------------------------------------------------------------------------------------------------------
    fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    fn send(&mut self, command: &str, source: &str) -> Option<Value> {
        match self.store.send(command, source) {
            Ok(cmd) => {
                let stopped = if self.alive { "" } else { " · ■ motor parado: vale no próximo orq resume" };
                self.say(format!("› enviado: {}{stopped}", command.replace('\n', " ")));
                Some(cmd)
            }
            Err(err) => {
                self.say(format!("✗ não foi possível gravar na caixa de entrada: {err:#}"));
                None
            }
        }
    }

    fn submit(&mut self, command: String) {
        let is_ask = command.starts_with("/ask ");
        if let Some(cmd) = self.send(&command, "painel")
            && is_ask
        {
            self.pending_ops.insert(st(&cmd, "id").to_string());
            self.say("› pedido enviado ao operador: a proposta aparece aqui para você confirmar");
        }
    }

    fn answer(&mut self, n: usize) {
        let Some(ask) = self.ask() else { return };
        let options = g(ask, "options").as_array().map_or(0, Vec::len);
        let id = st(ask, "id").to_string();
        if n <= options {
            self.send(&format!("/answer {id} {n}"), "painel");
        } else {
            self.say(format!("✗ a pergunta tem {options} opções: use 1–{options} ou i para escrever"));
        }
    }

    fn edit(&mut self) -> Outcome {
        let Some(id) = self.task_id() else { return Outcome::Continue };
        let t = g(g(&self.state, "tasks"), &id);
        if truthy(g(t, "phase")) {
            self.say(format!("✗ {id} já começou: mande uma instrução (i)"));
            return Outcome::Continue;
        }
        let plan = self.tab == Tab::Task && self.section == 1;
        let path = if plan { self.store.dir.join(&id).join("plan.md") } else { Path::new(st(&self.state, "queue")).join(format!("{id}.md")) };
        if plan && !(truthy(g(t, "draft")) && path.is_file()) {
            self.say(format!("✗ {id} ainda não tem rascunho de plano"));
            return Outcome::Continue;
        }
        if !path.is_file() {
            self.say(format!("✗ arquivo não encontrado: {}", path.display()));
            return Outcome::Continue;
        }
        Outcome::Edit(EditJob { path, task: id, plan })
    }

    /// Depois do editor: texto vazio é desfeito; mudança vira evento (o motor a trata como restrição do dono).
    pub fn edited(&mut self, job: &EditJob, before: &str) {
        let after = std::fs::read_to_string(&job.path).unwrap_or_default();
        if after.trim().is_empty() {
            let restored = write_atomic(&job.path, before);
            self.say(match restored {
                Ok(()) => "✗ o texto não pode ficar vazio: mantive o anterior".to_string(),
                Err(err) => format!("✗ o texto ficou vazio e não consegui restaurar: {err:#}"),
            });
        } else if after == before {
            self.say("nada mudou");
        } else if job.plan {
            self.store.event("plan_edit", json!({"task": job.task, "manual": true}));
            self.say(format!("› plano de {} editado: vale como restrição na revalidação", job.task));
        } else {
            self.store.notice("control", "Texto da tarefa editado pelo painel.", &job.task);
            self.say(format!("› {} editada", job.task));
        }
        self.refresh();
    }

    fn pick(&mut self, delta: isize) {
        let last = self.rows.len().saturating_sub(1) as isize;
        let next = (self.selected as isize + delta).clamp(0, last.max(0)) as usize;
        self.follow_task = false;
        if next != self.selected {
            self.selected = next;
            self.scrolls.retain(|(tab, _), _| !matches!(tab, Tab::Overview | Tab::Task));
            self.read_activity();
            self.read_feed();
        }
    }

    fn scroll(&mut self, delta: isize) {
        let section = if self.tab == Tab::Task { self.section } else { 0 };
        let at = self.scrolls.entry((self.tab, section)).or_default();
        *at = at.saturating_add_signed(delta); // o desenho limita ao fim do texto
    }

    fn navigate(&mut self, delta: isize) {
        match self.tab {
            Tab::Overview if self.pane == Pane::Tasks => self.pick(delta),
            Tab::Overview => self.scroll_pane(self.pane, delta),
            Tab::Timeline => {
                let last = self.timeline.len().saturating_sub(1) as isize;
                self.timeline_at = (self.timeline_at as isize).saturating_add(delta).clamp(0, last.max(0)) as usize;
            }
            Tab::Stream => {
                let total = if self.task_only { self.activity.as_ref().map_or(0, |a| a.2.len()) } else { self.stream.len() };
                self.stream_back = (self.stream_back as isize).saturating_sub(delta).clamp(0, total as isize) as usize;
            }
            _ => self.scroll(delta),
        }
    }

    fn scroll_pane(&mut self, pane: Pane, delta: isize) {
        // sem mensagem, a coluna do chat mostra o resumo, que rola do começo
        if pane == Pane::Chat && self.feed.as_ref().is_some_and(|f| f.messages.is_empty()) {
            self.scroll(delta);
        }
        if let Some(feed) = self.feed.as_mut() {
            if pane == Pane::Chat { feed.chat.scroll(delta) } else { feed.live.scroll(delta) }
        }
    }

    pub(super) fn hit(&self, area: Rect, hit: Hit) {
        self.hits.borrow_mut().push((area, hit));
    }

    fn open_event(&mut self) {
        if let Some((ev, _)) = self.timeline.get(self.timeline_at) {
            self.overlay = Some(Overlay::Detail { ev: *ev, scroll: 0 });
        }
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        let wheel = match mouse.kind {
            MouseEventKind::ScrollUp => -1,
            MouseEventKind::ScrollDown => 1,
            MouseEventKind::Down(MouseButton::Left) => 0,
            _ => return,
        };
        match self.overlay.as_mut() {
            Some(Overlay::Detail { scroll, .. }) => {
                *scroll = scroll.saturating_add_signed(wheel * WHEEL);
                return;
            }
            Some(Overlay::Help) if wheel == 0 => {
                self.overlay = None;
                self.next_proposal();
                return;
            }
            Some(_) => return, // texto por enviar ou comando por confirmar: só pelo teclado
            None => {}
        }
        let at = Position::new(mouse.column, mouse.row);
        let over: Vec<Hit> = self.hits.borrow().iter().rev().filter(|(area, _)| area.contains(at)).map(|(_, hit)| hit.clone()).collect();
        if wheel != 0 {
            match over.iter().find_map(|h| if let Hit::Pane(pane) = h { Some(*pane) } else { None }) {
                Some(Pane::Tasks) => self.pick(wheel),
                Some(pane) => self.scroll_pane(pane, wheel * WHEEL),
                None if self.tab != Tab::Overview => self.navigate(wheel * WHEEL),
                None => {}
            }
            return;
        }
        self.armed = None;
        if let Some(pane) = over.iter().find_map(|h| if let Hit::Pane(pane) = h { Some(*pane) } else { None }) {
            self.pane = pane;
        }
        match over.into_iter().next() {
            Some(Hit::Tab(tab)) => self.tab = tab,
            Some(Hit::Section(section)) => self.section = section,
            Some(Hit::Task(i)) if i == self.selected => self.tab = Tab::Task,
            Some(Hit::Task(i)) => self.pick(i as isize - self.selected as isize),
            Some(Hit::Event(i)) if i == self.timeline_at => self.open_event(),
            Some(Hit::Event(i)) => self.timeline_at = i,
            Some(Hit::Follow(pane)) => {
                if let Some(feed) = self.feed.as_mut() {
                    *(if pane == Pane::Chat { &mut feed.chat } else { &mut feed.live }) = Default::default();
                }
            }
            Some(Hit::Option(ask, n)) => self.armed = Some((ask, n)),
            Some(Hit::Pane(_)) | None => {}
        }
    }

    fn next_proposal(&mut self) {
        if self.overlay.is_none() {
            self.overlay = self.proposals.pop_front().map(|(reply, commands)| Overlay::Confirm { reply, commands });
        }
    }

    fn overlay_key(&mut self, key: KeyEvent) {
        let Some(overlay) = self.overlay.as_mut() else { return };
        match overlay {
            Overlay::Help => self.overlay = None,
            Overlay::Compose(composer) => match composer.on_key(key) {
                Done::Open => {}
                Done::Close => self.overlay = None,
                Done::Send(command) => {
                    self.overlay = None;
                    self.submit(command);
                }
            },
            Overlay::Confirm { commands, .. } => match key.code {
                KeyCode::Char('y' | 's') | KeyCode::Enter if !commands.is_empty() => {
                    let commands = std::mem::take(commands);
                    self.overlay = None;
                    for command in &commands {
                        let _ = self.store.send(command, "operador (confirmado)");
                    }
                    self.say(format!("› {} comando(s) do operador enviado(s)", commands.len()));
                }
                KeyCode::Char('n') | KeyCode::Esc | KeyCode::Enter => {
                    let had = !commands.is_empty();
                    self.overlay = None;
                    if had {
                        self.say("comandos do operador descartados");
                    }
                }
                _ => {}
            },
            Overlay::Detail { ev, scroll } => match key.code {
                KeyCode::Up => *scroll = scroll.saturating_sub(1),
                KeyCode::Down => *scroll += 1,
                KeyCode::PageUp => *scroll = scroll.saturating_sub(10),
                KeyCode::PageDown => *scroll += 10,
                KeyCode::Char(c @ '1'..='9') => {
                    let e = &self.events[*ev];
                    let option = g(e, "options").as_array().and_then(|o| o.get(c as usize - '1' as usize)).map(|o| st(o, "id").to_string());
                    if let Some(option) = option.filter(|_| st(e, "type") == "decision" && truthy(g(e, "qid"))) {
                        let command = format!("/decision {} {option}", st(e, "qid"));
                        self.overlay = None;
                        self.send(&command, "painel");
                    }
                }
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.overlay = None,
                _ => {}
            },
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Outcome {
        if key.kind != KeyEventKind::Press {
            return Outcome::Continue;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c' | 'q')) {
            return Outcome::Quit;
        }
        if self.overlay.is_some() {
            self.overlay_key(key);
            self.next_proposal();
            return Outcome::Continue;
        }
        if let Some((ask, n)) = self.armed.take() {
            // a pergunta pode ter sido respondida ou trocada depois do clique
            if matches!(key.code, KeyCode::Enter | KeyCode::Esc) {
                if key.code == KeyCode::Enter && self.ask().is_some_and(|a| st(a, "id") == ask) {
                    self.answer(n);
                }
                return Outcome::Continue;
            }
        }
        let at = TABS.iter().position(|t| t.0 == self.tab).unwrap_or(0);
        match key.code {
            KeyCode::Char('m') => {
                self.mouse = !self.mouse;
                self.say(if self.mouse { "mouse ligado · shift + arrastar seleciona texto" } else { "mouse desligado: arraste para selecionar texto · m liga" });
            }
            KeyCode::Char('q') => return Outcome::Quit,
            KeyCode::Tab => self.tab = TABS[(at + 1) % TABS.len()].0,
            KeyCode::BackTab => self.tab = TABS[(at + TABS.len() - 1) % TABS.len()].0,
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Char('i') => {
                let ids: Vec<String> = self.rows.iter().map(|r| r.id.clone()).collect();
                let ask = self.ask().map(|a| st(a, "id").to_string());
                let composer = Composer::new(&ids, self.task_id().as_deref(), ask.as_deref(), self.paused());
                self.overlay = Some(Overlay::Compose(Box::new(composer)));
            }
            KeyCode::Char('p') => {
                let command = if self.paused() { "/resume" } else { "/pause" };
                self.send(command, "painel");
            }
            KeyCode::Char('n') => match self.task_id() {
                Some(id) => {
                    self.send(&format!("/narrate {id}"), "painel");
                }
                None => self.say("✗ a fila não tem tarefas"),
            },
            KeyCode::Char('e') => return self.edit(),
            KeyCode::Char('f') => {
                self.follow_all();
                self.refresh();
                self.stream_back = 0;
                self.timeline_at = self.timeline.len().saturating_sub(1);
            }
            KeyCode::Char('a') => {
                self.task_only = !self.task_only;
                self.stream_back = 0;
                self.read_activity();
            }
            KeyCode::Char('[') => self.pick(-1),
            KeyCode::Char(']') => self.pick(1),
            KeyCode::Char(c @ '1'..='9') => self.answer(c as usize - '0' as usize),
            KeyCode::Char(c) => {
                if let Some(tab) = TABS.iter().find(|t| t.2 == c) {
                    self.tab = tab.0;
                }
            }
            KeyCode::Up => self.navigate(-1),
            KeyCode::Down => self.navigate(1),
            KeyCode::PageUp => self.navigate(-10),
            KeyCode::PageDown => self.navigate(10),
            KeyCode::Home => self.navigate(isize::MIN / 2),
            KeyCode::End => self.navigate(isize::MAX / 2),
            KeyCode::Left if self.tab == Tab::Overview => self.focus_next(-1),
            KeyCode::Right if self.tab == Tab::Overview => self.focus_next(1),
            KeyCode::Left if self.tab == Tab::Task => self.section = (self.section + SECTIONS.len() - 1) % SECTIONS.len(),
            KeyCode::Right if self.tab == Tab::Task => self.section = (self.section + 1) % SECTIONS.len(),
            KeyCode::Enter => match self.tab {
                Tab::Overview => self.tab = Tab::Task,
                Tab::Timeline => self.open_event(),
                _ => {}
            },
            KeyCode::Esc if self.tab == Tab::Task => self.tab = Tab::Overview,
            _ => {}
        }
        Outcome::Continue
    }

    // --- desenho ----------------------------------------------------------------------------------------------------
    /// Texto já quebrado, com rolagem: `key` guarda a posição; a barra aparece quando o texto não cabe.
    pub(super) fn paint(&mut self, f: &mut Frame, area: Rect, lines: Vec<Line<'static>>, key: (Tab, usize)) {
        let height = area.height as usize;
        let max = lines.len().saturating_sub(height);
        let at = self.scrolls.entry(key).or_default();
        *at = (*at).min(max);
        let shown: Vec<Line> = lines.into_iter().skip(*at).take(height).collect();
        f.render_widget(Paragraph::new(shown), Rect { width: area.width.saturating_sub(1), ..area });
        if max > 0 {
            let mut state = ScrollbarState::new(max).position(*at).viewport_content_length(height);
            let bar = Scrollbar::new(ScrollbarOrientation::VerticalRight).begin_symbol(None).end_symbol(None).track_symbol(Some("│")).track_style(dim()).thumb_symbol("┃");
            f.render_stateful_widget(bar, area, &mut state);
        }
    }

    pub(super) fn summary(&mut self, id: &str, width: usize) -> Vec<Line<'static>> {
        let dir = self.store.dir.join(id);
        // terminada: o report (entrega e como validar) vale mais que o último resumo do narrador, que é do meio do caminho
        let done = self.rows.iter().any(|r| r.id == id && matches!(r.glyph.as_str(), "✓" | "✗" | "⊘"));
        for name in if done { ["report.md", "narrative.md"] } else { ["narrative.md", "report.md"] } {
            if let Some(lines) = self.doc(&dir.join(name), width) {
                return lines;
            }
        }
        let mut out = vec![Line::styled("Sem resumo ainda.", bold()), Line::styled("n pede ao narrador o resumo desta tarefa.", dim()), Line::default()];
        let lines: Vec<String> = self.events.iter().filter(|e| st(e, "task") == id).filter_map(event_line).collect();
        if lines.is_empty() {
            let file = Path::new(st(&self.state, "queue")).join(format!("{id}.md"));
            out.push(Line::styled("A tarefa, como está na fila", bold()));
            out.extend(self.doc(&file, width).unwrap_or_default());
        } else {
            out.push(Line::styled("Últimos eventos", bold()));
            for line in &lines[lines.len().saturating_sub(8)..] {
                out.extend(wrap_plain(line, width).into_iter().map(Line::raw));
            }
        }
        out
    }

    fn section_lines(&mut self, id: &str, width: usize) -> Vec<Line<'static>> {
        let dir = self.store.dir.join(id);
        match self.section {
            0 => self.summary(id, width),
            1 => self.doc(&dir.join("plan.md"), width).unwrap_or_else(|| {
                let mut out = weighted(vec![("Sem plano ainda: o planejador escreve quando a tarefa começa (ou antes, com [plan] ahead).".into(), Weight::Faint)], width);
                let file = Path::new(st(&self.state, "queue")).join(format!("{id}.md"));
                out.push(Line::default());
                out.push(Line::styled("A tarefa, como está na fila", bold()));
                out.extend(self.doc(&file, width).unwrap_or_default());
                out
            }),
            2 => self.doc(&dir.join("decisions.md"), width).unwrap_or_else(|| {
                weighted(vec![("Nenhuma decisão registrada: as respostas do conselho e as suas aparecem aqui.".into(), Weight::Faint)], width)
            }),
            3 => {
                let steps = model::task_steps(&self.store.dir, &self.state, &self.events, id, now(), &mut self.splits);
                let mut lines = model::steps_lines(&steps);
                lines.push((String::new(), Weight::Normal));
                lines.push(("Custo estimado".into(), Weight::Strong));
                lines.extend(view::cost_lines(&self.store, id).into_iter().map(|l| (l, Weight::Normal)));
                weighted(lines, width)
            }
            _ => match self.diffs.get(id).and_then(|d| d.2.as_ref()) {
                None => weighted(vec![("Nenhuma entrega registrada ainda: o diff aparece quando a tarefa começa a mudar o código.".into(), Weight::Faint)], width),
                Some(diff) => {
                    let mut lines = vec![(diff.summary(), Weight::Strong), (String::new(), Weight::Normal)];
                    let mut files = diff.files.clone();
                    files.sort_by_key(|f| std::cmp::Reverse(f.0 + f.1));
                    lines.extend(files.iter().map(|(add, rem, path)| (format!("+{add:<5} −{rem:<5} {path}"), Weight::Normal)));
                    if files.is_empty() && diff.nfiles > 0 {
                        lines.push(("(run antiga: sem detalhe por arquivo)".into(), Weight::Faint));
                    }
                    weighted(lines, width)
                }
            },
        }
    }

    fn header(&self, f: &mut Frame, area: Rect) {
        let events = current_events(&self.events);
        let at = now();
        let status = view::engine_status(&self.state, &events, self.alive, at);
        let (icon, style) = match status.as_str() {
            "rodando" if self.motion => (SPINNER[(self.started.elapsed().as_millis() / 100) as usize % SPINNER.len()], glyph_style("▶")),
            "rodando" => ("▶", glyph_style("▶")),
            "terminou" => ("✓", glyph_style("✓")),
            "parado" => ("■", bold()),
            _ => ("", glyph_style("⏸")), // pausado e esperando você já trazem o ⏸
        };
        let status = format!("{icon}{}{status} ", if icon.is_empty() { "" } else { " " });
        let [left, right] = Layout::horizontal([Constraint::Min(0), Constraint::Length(status.width() as u16)]).areas(Rect { height: 1, ..area });
        let queue = queue_label(Path::new(st(&self.state, "queue")));
        f.render_widget(Line::from(vec![Span::styled(" orq ", bold().fg(ACCENT)), Span::styled(queue, bold())]), left);
        f.render_widget(Paragraph::new(Line::styled(status, style)).alignment(Alignment::Right), right);

        let done = self.rows.iter().filter(|r| r.glyph == "✓" || r.glyph == "⊘").count();
        let mut parts = vec![format!("{done}/{} tarefas", self.rows.len())];
        if let Some(row) = self.rows.iter().find(|r| r.glyph == "▶" || r.glyph == "⏸") {
            parts.push(format!("{} {}", row.id, row.status));
        }
        let start = events.iter().find(|e| st(e, "type") == "run_start");
        let end = events.iter().find(|e| st(e, "type") == "run_end");
        if let Some(start) = start {
            parts.push(view::fmt_hms(Some(end.map_or(at, |e| epoch(st(e, "ts"))) - epoch(st(start, "ts")))));
        }
        let partial = if truthy(g(&self.state, "cost_unknown")) { " (parcial)" } else { "" };
        parts.push(format!("US$ {:.2} estimado{partial}", num(g(&self.state, "cost")).unwrap_or(0.0)));
        if end.is_none()
            && let Some(eta) = view::eta(&events, &self.rows, at, g(&self.state, "tasks"))
        {
            parts.push(format!("termina ~{}", view::clock(eta)));
        }
        f.render_widget(Line::styled(format!(" {}", clip(&parts.join(" · "), area.width.saturating_sub(2) as usize)), dim()), Rect { y: area.y + 1, height: 1, ..area });
    }

    fn tabs(&self, f: &mut Frame, area: Rect) {
        let mut spans = vec![Span::raw(" ")];
        let mut x = area.x + 1;
        for (tab, label, _) in TABS {
            let label = match (tab, self.task_id()) {
                (Tab::Task, Some(id)) => format!("{label} {id}"),
                _ => label.to_string(),
            };
            let width = label.width() as u16 + 2;
            self.hit(Rect { x, y: area.y, width, height: 1 }.intersection(area), Hit::Tab(tab));
            x += width + 1;
            if tab == self.tab {
                spans.push(Span::styled(format!(" {label} "), bold().add_modifier(Modifier::REVERSED)));
            } else {
                let mut chars = label.chars();
                let hot: String = chars.next().into_iter().collect();
                spans.push(Span::raw(" "));
                spans.push(Span::styled(hot, Style::new().add_modifier(Modifier::UNDERLINED)));
                spans.push(Span::raw(format!("{} ", chars.as_str())));
            }
            spans.push(Span::raw(" "));
        }
        f.render_widget(Line::from(spans), Rect { height: 1, ..area });
        f.render_widget(Line::styled("─".repeat(area.width as usize), dim()), Rect { y: area.y + 1, height: 1, ..area });
    }

    /// As linhas da pergunta e onde cai cada opção: (número, primeira linha, linhas). A escolhida por clique leva `›`,
    /// e o rodapé diz que falta o enter.
    fn ask_rows(&self, ask: &Value, width: usize) -> (Vec<Line<'static>>, Vec<(usize, usize, usize)>) {
        let armed = self.armed.as_ref().filter(|(id, _)| id == st(ask, "id")).map(|(_, n)| *n);
        let count = g(ask, "options").as_array().map_or(0, Vec::len);
        let first = 1 + usize::from(truthy(g(ask, "diagnosis")));
        let all = model::ask_lines(ask);
        let last = all.len() - 1;
        let (mut lines, mut options) = (Vec::new(), Vec::new());
        for (i, (text, weight)) in all.into_iter().enumerate() {
            let n = (i + 1).checked_sub(first).filter(|n| (1..=count).contains(n));
            let rows = match (n, armed) {
                (Some(n), Some(on)) if n == on => {
                    weighted(vec![(format!("› {}", text.trim_start()), weight)], width).into_iter().map(|l| l.style(bold().add_modifier(Modifier::REVERSED))).collect()
                }
                (None, Some(on)) if i == last => weighted(vec![(format!("enter confirma a opção {on} · esc desiste"), Weight::Strong)], width),
                _ => weighted(vec![(text, weight)], width),
            };
            if let Some(n) = n {
                options.push((n, lines.len(), rows.len()));
            }
            lines.extend(rows);
        }
        (lines, options)
    }

    fn band(&self, f: &mut Frame, area: Rect, ask: &Value, lines: Vec<Line<'static>>) {
        let title = format!(" ! Precisa de você · {} · {} ", st(ask, "task"), model::ask_kind(st(ask, "kind")));
        let block = Block::new().borders(Borders::ALL).border_style(Style::new().fg(Color::Yellow)).title(Span::styled(title, bold().fg(Color::Yellow)));
        let inner = block.inner(area);
        f.render_widget(block, area);
        f.render_widget(Paragraph::new(lines), Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner });
    }

    pub(super) fn task_list(&self, f: &mut Frame, area: Rect) {
        let width = area.width as usize;
        if self.rows.is_empty() {
            let text = format!("Fila vazia: nenhuma tarefa NN-nome.md em {}.", st(&self.state, "queue"));
            f.render_widget(Paragraph::new(weighted(vec![(text, Weight::Faint)], width.saturating_sub(2))), Rect { x: area.x + 1, width: area.width.saturating_sub(2), ..area });
            return;
        }
        let tall = self.rows.len() * 2 <= area.height as usize; // cabe o título de cada tarefa
        let visible = (area.height as usize / if tall { 2 } else { 1 }).max(1);
        let first = (self.selected + 1).saturating_sub(visible);
        let mut lines = Vec::new();
        for (i, row) in self.rows.iter().enumerate().skip(first).take(visible) {
            let on = i == self.selected;
            let left = format!("{}{} {}  {}", if on { "› " } else { "  " }, row.glyph, row.id, row.status);
            // do que não couber, ficam as primeiras partes inteiras (tempo, depois custo, depois diff)
            let room = width.saturating_sub(left.width() + 3);
            let mut extra = String::new();
            for part in row.extra.split(" · ") {
                let next = if extra.is_empty() { part.to_string() } else { format!("{extra} · {part}") };
                if next.width() > room {
                    break;
                }
                extra = next;
            }
            let gap = " ".repeat(width.saturating_sub(left.width() + extra.width() + 1));
            if on {
                lines.push(Line::styled(format!("{left}{gap}{extra} "), bold().add_modifier(Modifier::REVERSED)));
            } else {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(row.glyph.clone(), glyph_style(&row.glyph)),
                    Span::styled(format!(" {}", row.id), bold()),
                    Span::raw(format!("  {}", row.status)),
                    Span::styled(format!("{gap}{extra} "), dim()),
                ]));
            }
            let y = area.y + ((i - first) * if tall { 2 } else { 1 }) as u16;
            self.hit(Rect { y, height: if tall { 2 } else { 1 }, ..area }.intersection(area), Hit::Task(i));
            if tall {
                lines.push(Line::styled(format!("    {}", clip(&row.title, width.saturating_sub(5))), dim()));
            }
        }
        f.render_widget(Paragraph::new(lines), area);
    }

    fn task(&mut self, f: &mut Frame, area: Rect) {
        let Some(row) = self.rows.get(self.selected).cloned() else {
            f.render_widget(Line::styled(" A fila não tem tarefas.", dim()), area);
            return;
        };
        let area = Rect { x: area.x + 1, width: area.width.saturating_sub(1), ..area };
        let mut spans = Vec::new();
        let mut x = area.x;
        for (i, name) in SECTIONS.iter().enumerate() {
            self.hit(Rect { x, y: area.y, width: name.width() as u16, height: 1 }.intersection(area), Hit::Section(i));
            x += name.width() as u16 + 3;
            let style = if i == self.section { bold().add_modifier(Modifier::UNDERLINED) } else { dim() };
            spans.push(Span::styled(*name, style));
            spans.push(Span::raw("   "));
        }
        f.render_widget(Line::from(spans), Rect { height: 1, ..area });
        let width = area.width.saturating_sub(2) as usize;
        let head = Line::from(vec![
            Span::styled(row.glyph.clone(), glyph_style(&row.glyph)),
            Span::styled(format!(" {}  {}", row.id, row.status), bold()),
            Span::styled(clip(&format!("  {}  {}", row.extra, row.title), width.saturating_sub(row.id.width() + row.status.width() + 4)), dim()),
        ]);
        f.render_widget(head, Rect { y: area.y + 2, height: 1, ..area });
        let lines = self.section_lines(&row.id, width.min(MEASURE));
        self.paint(f, Rect { y: area.y + 4, height: area.height.saturating_sub(4), ..area }, lines, (Tab::Task, self.section));
    }

    fn stream(&self, f: &mut Frame, area: Rect) {
        let source: &[String] = match (&self.activity, self.task_only) {
            (Some((_, _, lines)), true) => lines,
            _ => &self.stream,
        };
        let scope = match self.task_id().filter(|_| self.task_only) {
            Some(id) => format!("só {id}"),
            None => "todas as tarefas".to_string(),
        };
        let follow = if self.stream_back == 0 { "▶ seguindo o fim".to_string() } else { format!("⏸ parado {} linhas atrás (f segue)", self.stream_back) };
        f.render_widget(Line::styled(format!(" {scope} · {follow}"), dim()), Rect { height: 1, ..area });
        let body = Rect { x: area.x + 1, y: area.y + 1, width: area.width.saturating_sub(2), height: area.height.saturating_sub(1) };
        if source.is_empty() {
            let text = if self.task_only { "Esta tarefa ainda não escreveu nada no stream." } else { "Nada no stream ainda: a saída dos harnesses aparece aqui quando a primeira chamada começa." };
            f.render_widget(Paragraph::new(weighted(vec![(text.into(), Weight::Faint)], body.width as usize)), body);
            return;
        }
        let end = source.len().saturating_sub(self.stream_back).max(1);
        let mut rows: Vec<Line> = Vec::new();
        for line in source[..end].iter().rev() {
            if rows.len() >= body.height as usize {
                break;
            }
            let timed = line.len() > 9 && line.as_bytes()[2] == b':' && line.as_bytes()[5] == b':' && line.as_bytes()[8] == b' ';
            for (n, row) in wrap_plain(line, body.width as usize).into_iter().enumerate().rev() {
                rows.push(if line.starts_with("── ") {
                    Line::styled(row, dim())
                } else if timed && n == 0 && row.len() >= 8 && row.is_char_boundary(8) {
                    Line::from(vec![Span::styled(row[..8].to_string(), dim()), Span::raw(row[8..].to_string())])
                } else {
                    Line::raw(row)
                });
            }
        }
        rows.reverse();
        let skip = rows.len().saturating_sub(body.height as usize);
        f.render_widget(Paragraph::new(rows.split_off(skip)), body);
    }

    fn timeline(&self, f: &mut Frame, area: Rect) {
        let width = area.width.saturating_sub(1) as usize;
        if self.timeline.is_empty() {
            f.render_widget(Line::styled(" Nenhum evento ainda: plano, decisões, revisões e avisos aparecem aqui.", dim()), area);
            return;
        }
        let visible = area.height as usize;
        let first = (self.timeline_at + 1).saturating_sub(visible);
        let lines: Vec<Line> = self.timeline.iter().enumerate().skip(first).take(visible).map(|(i, (ev, text))| {
            self.hit(Rect { y: area.y + (i - first) as u16, height: 1, ..area }, Hit::Event(i));
            let kind = st(&self.events[*ev], "type");
            if i == self.timeline_at {
                let text = clip(&format!("› {text}"), width);
                let fill = " ".repeat(width.saturating_sub(text.width()));
                Line::styled(format!("{text}{fill}"), bold().add_modifier(Modifier::REVERSED))
            } else {
                let style = if matches!(kind, "task_start" | "task_end" | "ask") { bold() } else { Style::new() };
                Line::from(vec![Span::raw("  "), Span::styled(text.get(..5).unwrap_or("").to_string(), dim()), Span::styled(clip(text.get(5..).unwrap_or(text), width.saturating_sub(7)), style)])
            }
        }).collect();
        f.render_widget(Paragraph::new(lines), area);
    }

    fn journal(&mut self, f: &mut Frame, area: Rect) {
        let area = Rect { x: area.x + 1, width: area.width.saturating_sub(1), ..area };
        let width = (area.width.saturating_sub(2) as usize).min(MEASURE);
        let path = self.store.journal_path.clone();
        let lines = self.doc(&path, width).unwrap_or_else(|| weighted(vec![("O journal ainda está vazio: ele é escrito a cada evento da execução.".into(), Weight::Faint)], width));
        self.paint(f, area, lines, (Tab::Journal, 0));
    }

    fn footer(&mut self, f: &mut Frame, area: Rect) {
        if self.toast.as_ref().is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(6)) {
            self.toast = None;
        }
        if let Some((text, _)) = &self.toast {
            f.render_widget(Line::styled(format!(" {}", clip(text, area.width.saturating_sub(2) as usize)), bold()), area);
            return;
        }
        let keys = match self.tab {
            Tab::Overview => "←→ painel · ↑↓ tarefa ou rola · f segue · enter abre · i instrução · n narrador agora · e edita · p pausa · tab abas · ? teclas · q sai",
            Tab::Task => "←→ seção · [ ] tarefa · ↑↓ rola · i instrução · n resumo · e edita · esc volta · ? teclas · q sai",
            Tab::Stream => "↑↓ rola · f segue o fim · a tudo/só a tarefa · [ ] tarefa · i instrução · ? teclas · q sai",
            Tab::Timeline => "↑↓ evento · enter detalhe · f vai ao fim · i instrução · ? teclas · q sai",
            Tab::Journal => "↑↓ pgup pgdn rola · i instrução · ? teclas · q sai",
        };
        f.render_widget(Line::styled(format!(" {}", clip(keys, area.width.saturating_sub(2) as usize)), dim()), area);
    }

    fn overlay(&mut self, f: &mut Frame, screen: Rect) {
        let Some(overlay) = self.overlay.as_mut() else { return };
        match overlay {
            Overlay::Compose(composer) => composer.draw(f, screen, self.alive),
            Overlay::Help => {
                let area = centered(screen, 92, KEYS.len() as u16 + 2);
                let pad = KEYS.iter().map(|k| k.0.width()).max().unwrap_or(0);
                let lines: Vec<Line> = KEYS.iter().map(|(key, what)| Line::from(vec![Span::styled(format!(" {key}{}  ", " ".repeat(pad - key.width())), bold()), Span::raw(*what)])).collect();
                f.render_widget(Clear, area);
                f.render_widget(Paragraph::new(lines).block(Block::new().borders(Borders::ALL).border_style(dim()).title(" Teclas ").title_bottom(Line::styled(" qualquer tecla fecha ", dim()))), area);
            }
            Overlay::Confirm { reply, commands } => {
                let width = screen.width.saturating_sub(6).min(96);
                let inner = width.saturating_sub(4) as usize;
                let mut lines = weighted(vec![(reply.clone(), Weight::Normal)], inner);
                if !commands.is_empty() {
                    lines.push(Line::default());
                    lines.push(Line::styled("Comandos propostos", bold()));
                    lines.extend(commands.iter().flat_map(|c| wrap_plain(&format!("  {c}"), inner)).map(|row| Line::styled(row, Style::new().fg(ACCENT))));
                }
                let keys = if commands.is_empty() { " enter fecha " } else { " y aplica · n descarta " };
                let area = centered(screen, width, lines.len() as u16 + 2);
                f.render_widget(Clear, area);
                let block = Block::new().borders(Borders::ALL).border_style(Style::new().fg(ACCENT)).title(" Operador ").title_bottom(Line::styled(keys, bold()));
                let text = block.inner(area);
                f.render_widget(block, area);
                f.render_widget(Paragraph::new(lines), Rect { x: text.x + 1, width: text.width.saturating_sub(2), ..text });
            }
            Overlay::Detail { ev, scroll } => {
                let e = &self.events[*ev];
                let area = centered(screen, screen.width.saturating_sub(6).min(110), screen.height.saturating_sub(4));
                let width = area.width.saturating_sub(5) as usize;
                let body = section(e).unwrap_or_else(|| format!("```\n{}\n```", serde_json::to_string_pretty(e).unwrap_or_default()));
                let mut lines = markdown::render(&body, width);
                let options: Vec<&Value> = g(e, "options").as_array().into_iter().flatten().collect();
                let switch = st(e, "type") == "decision" && truthy(g(e, "qid")) && !options.is_empty();
                if switch {
                    lines.push(Line::default());
                    lines.push(Line::styled("Trocar a escolha", bold()));
                    for (i, o) in options.iter().enumerate() {
                        let current = st(o, "id") == st(e, "choice");
                        lines.push(Line::styled(format!(" {}  {} — {}{}", i + 1, st(o, "id"), st(o, "label"), if current { "  ● escolha atual" } else { "" }), if current { dim() } else { Style::new() }));
                    }
                }
                let keys = if switch { " 1–9 troca a escolha · ↑↓ rola · esc fecha " } else { " ↑↓ rola · esc fecha " };
                f.render_widget(Clear, area);
                let block = Block::new().borders(Borders::ALL).border_style(dim()).title(" Detalhe ").title_bottom(Line::styled(keys, dim()));
                let text = block.inner(area);
                f.render_widget(block, area);
                *scroll = (*scroll).min(lines.len().saturating_sub(text.height as usize));
                let shown: Vec<Line> = lines.into_iter().skip(*scroll).take(text.height as usize).collect();
                f.render_widget(Paragraph::new(shown), Rect { x: text.x + 1, width: text.width.saturating_sub(2), ..text });
            }
        }
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let screen = f.area();
        if screen.width < 40 || screen.height < 10 {
            f.render_widget(Paragraph::new("Janela pequena demais para o painel: aumente para pelo menos 40×10.").wrap(ratatui::widgets::Wrap { trim: true }), screen);
            return;
        }
        let ask = self.ask().cloned();
        self.hits.borrow_mut().clear();
        let (ask_lines, options) = ask.as_ref().map(|a| self.ask_rows(a, screen.width.saturating_sub(4) as usize)).unwrap_or_default();
        let band = if ask.is_some() { (ask_lines.len() as u16 + 2).min((screen.height.saturating_sub(5) * 9 / 20).max(4)) } else { 0 };
        let [header, tabs, band, body, footer] =
            Layout::vertical([Constraint::Length(2), Constraint::Length(2), Constraint::Length(band), Constraint::Min(3), Constraint::Length(1)]).areas(screen);
        self.header(f, header);
        self.tabs(f, tabs);
        if let Some(ask) = &ask {
            for (n, from, rows) in options {
                let area = Rect { x: band.x + 1, y: band.y + 1 + from as u16, width: band.width.saturating_sub(2), height: rows as u16 };
                let inside = Rect { y: band.y + 1, height: band.height.saturating_sub(2), ..band };
                self.hit(area.intersection(inside), Hit::Option(st(ask, "id").to_string(), n));
            }
            self.band(f, band, ask, ask_lines);
        }
        match self.tab {
            Tab::Overview => self.overview(f, body),
            Tab::Task => self.task(f, body),
            Tab::Stream => self.stream(f, body),
            Tab::Timeline => self.timeline(f, body),
            Tab::Journal => self.journal(f, body),
        }
        self.footer(f, footer);
        self.overlay(f, screen);
    }
}

fn editor(path: &Path) -> std::io::Result<std::process::ExitStatus> {
    let command = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR")).unwrap_or_else(|_| "nano".into());
    let mut words = command.split_whitespace();
    std::process::Command::new(words.next().unwrap_or("nano")).args(words).arg(path).status()
}

/// Terminal sem suporte ao mouse ignora a sequência: o painel segue só com o teclado.
fn capture_mouse(on: bool) {
    let _ = if on { execute!(std::io::stdout(), EnableMouseCapture) } else { execute!(std::io::stdout(), DisableMouseCapture) };
}

/// O painel em primeiro plano, até `q`. Não toca no motor: só lê o run dir e escreve na inbox.
pub fn run(run_dir: &Path, motion: bool, mouse: bool) -> Result<()> {
    let mut app = App::new(run_dir, motion);
    app.mouse = mouse;
    let mut terminal = ratatui::init();
    // o hook do ratatui devolve o terminal num panic, mas não solta o mouse
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        capture_mouse(false);
        hook(info);
    }));
    let mut captured = false;
    let mut refreshed = Instant::now();
    let result = loop {
        if captured != app.mouse {
            captured = app.mouse;
            capture_mouse(captured);
        }
        if refreshed.elapsed() >= Duration::from_millis(500) {
            app.refresh();
            refreshed = Instant::now();
        }
        if let Err(err) = terminal.draw(|f| app.draw(f)) {
            break Err(err.into());
        }
        let mut wait = Duration::from_millis(100);
        // o mouse manda rajadas (cada movimento, cada passo da roda): trata as da roda juntas e desenha uma vez
        let key = loop {
            match event::poll(wait) {
                Ok(true) => {}
                Ok(false) => break Ok(None),
                Err(err) => break Err(err),
            }
            match event::read() {
                Ok(Event::Key(key)) => break Ok(Some(key)),
                Ok(Event::Mouse(mouse)) => {
                    app.on_mouse(mouse);
                    if matches!(mouse.kind, MouseEventKind::Down(_)) {
                        break Ok(None); // o próximo clique já é sobre a tela nova
                    }
                    wait = Duration::ZERO;
                }
                Ok(_) => break Ok(None),
                Err(err) => break Err(err),
            }
        };
        let key = match key {
            Ok(Some(key)) => key,
            Ok(None) => continue,
            Err(err) => break Err(err.into()),
        };
        match app.on_key(key) {
            Outcome::Continue => {}
            Outcome::Quit => break Ok(()),
            Outcome::Edit(job) => {
                let before = std::fs::read_to_string(&job.path).unwrap_or_default();
                capture_mouse(false);
                captured = false;
                ratatui::restore();
                let ran = editor(&job.path);
                terminal = ratatui::init();
                match ran {
                    Ok(_) => app.edited(&job, &before),
                    Err(err) => app.say(format!("✗ não consegui abrir o editor ($VISUAL/$EDITOR): {err}")),
                }
            }
        }
    };
    capture_mouse(false);
    ratatui::restore();
    result
}
