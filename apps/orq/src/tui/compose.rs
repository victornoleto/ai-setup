//! Compositor de instrução: alvo (fila ou tarefa) → ação → texto → Enter. A linha "envia:" mostra o comando exato
//! que vai para a inbox, antes de enviar.
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui_textarea::TextArea;

use super::markdown::ACCENT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Answer,
    Note,
    Ask,
    Add,
    Plan,
    Skip,
    Pause,
    Stop,
}

impl Kind {
    pub fn label(self, paused: bool) -> &'static str {
        match self {
            Kind::Answer => "resposta",
            Kind::Note => "nota",
            Kind::Ask => "operador",
            Kind::Add => "nova tarefa",
            Kind::Plan => "refazer plano",
            Kind::Skip => "pular",
            Kind::Pause if paused => "continuar",
            Kind::Pause => "pausar",
            Kind::Stop => "parar",
        }
    }

    fn takes_text(self) -> bool {
        !matches!(self, Kind::Skip | Kind::Pause | Kind::Stop)
    }

    fn needs_task(self) -> bool {
        matches!(self, Kind::Plan | Kind::Skip)
    }
}

pub enum Done {
    Open,
    Close,
    Send(String),
}

pub struct Composer {
    /// "" é a fila inteira; o resto são ids de tarefa.
    pub targets: Vec<String>,
    pub target: usize,
    pub kinds: Vec<Kind>,
    pub kind: usize,
    pub text: TextArea<'static>,
    pub error: String,
    ask: String,
    paused: bool,
}

impl Composer {
    pub fn new(tasks: &[String], selected: Option<&str>, ask: Option<&str>, paused: bool) -> Composer {
        let mut targets = vec![String::new()];
        targets.extend(tasks.iter().cloned());
        let mut kinds = vec![Kind::Note, Kind::Ask, Kind::Add, Kind::Plan, Kind::Skip, Kind::Pause, Kind::Stop];
        if ask.is_some() {
            kinds.insert(0, Kind::Answer); // com pergunta aberta, o texto é a resposta
        }
        let target = selected.and_then(|id| targets.iter().position(|t| t == id)).unwrap_or(0);
        let mut text = TextArea::default();
        text.set_cursor_line_style(Style::new());
        text.set_placeholder_style(Style::new().add_modifier(Modifier::DIM));
        let mut composer = Composer { targets, target, kinds, kind: 0, text, error: String::new(), ask: ask.unwrap_or("").to_string(), paused };
        composer.retitle();
        composer
    }

    pub fn kind(&self) -> Kind {
        self.kinds[self.kind]
    }

    fn task(&self) -> &str {
        &self.targets[self.target]
    }

    fn body(&self) -> String {
        self.text.lines().join("\n").trim().to_string()
    }

    /// O que a ação faz com este alvo, em uma frase.
    pub fn hint(&self) -> String {
        let task = self.task();
        let on = if task.is_empty() { "todas as tarefas que ainda vão rodar".to_string() } else { task.to_string() };
        match self.kind() {
            Kind::Answer => "Responde a pergunta aberta com o seu texto, no lugar das opções.".into(),
            Kind::Note => format!("Entra como instrução nos próximos prompts de {on}."),
            Kind::Ask => "Pede em texto livre: o operador (LLM) propõe comandos e você confirma antes de valer.".into(),
            Kind::Add if task.is_empty() => "Cria uma tarefa no fim da fila com este texto.".into(),
            Kind::Add => format!("Cria uma tarefa logo depois de {task} com este texto."),
            Kind::Plan => format!("Refaz o rascunho do plano de {on} seguindo a instrução."),
            Kind::Skip => format!("Pula {on}: ela não roda nesta execução."),
            Kind::Pause if self.paused => "Retoma a execução pausada.".into(),
            Kind::Pause => "Pausa no próximo ponto seguro; a chamada em curso termina antes.".into(),
            Kind::Stop => "Para o motor. `orq resume` continua de onde parou.".into(),
        }
    }

    /// O comando que vai para a inbox, ou o que falta para poder enviar.
    pub fn command(&self) -> Result<String, String> {
        let (kind, task, body) = (self.kind(), self.task(), self.body());
        if kind.needs_task() && task.is_empty() {
            return Err("escolha uma tarefa como alvo (ctrl+t)".into());
        }
        if kind.takes_text() && body.is_empty() {
            return Err("escreva o texto".into());
        }
        if kind.takes_text() && body.starts_with('/') {
            return Ok(body); // comando escrito à mão vai como está
        }
        let flag = |name: &str| if task.is_empty() { String::new() } else { format!("--{name} {task} ") };
        Ok(match kind {
            Kind::Answer => format!("/answer {} {body}", self.ask),
            Kind::Note => format!("/note {}{body}", flag("task")),
            Kind::Ask => format!("/ask {body}"),
            Kind::Add => format!("/add {}{body}", flag("after")),
            Kind::Plan => format!("/plan {task} {body}"),
            Kind::Skip => format!("/skip {task}"),
            Kind::Pause => if self.paused { "/resume" } else { "/pause" }.to_string(),
            Kind::Stop => "/stop".to_string(),
        })
    }

    fn retitle(&mut self) {
        let placeholder = match self.kind() {
            Kind::Answer => "Sua resposta…",
            Kind::Note => "Ex.: use a API v2, não mexa nas migrations…",
            Kind::Ask => "Ex.: pule as tarefas de documentação e refaça o plano da 03…",
            Kind::Add => "O que a nova tarefa deve entregar e como saber que está pronta…",
            Kind::Plan => "O que mudar no plano…",
            _ => "Esta ação não leva texto: enter envia.",
        };
        self.text.set_placeholder_text(placeholder);
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Done {
        self.error.clear();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return Done::Close,
            KeyCode::Tab => self.kind = (self.kind + 1) % self.kinds.len(),
            KeyCode::BackTab => self.kind = (self.kind + self.kinds.len() - 1) % self.kinds.len(),
            KeyCode::Char('t') if ctrl => self.target = (self.target + 1) % self.targets.len(),
            KeyCode::Enter if key.modifiers.contains(KeyModifiers::ALT) => self.text.insert_newline(),
            KeyCode::Char('j') if ctrl => self.text.insert_newline(),
            KeyCode::Enter => match self.command() {
                Ok(cmd) => return Done::Send(cmd),
                Err(missing) => self.error = missing,
            },
            _ if self.kind().takes_text() => {
                self.text.input(key);
            }
            _ => {}
        }
        self.retitle();
        Done::Open
    }

    pub fn draw(&self, f: &mut Frame, screen: Rect, alive: bool) {
        let width = screen.width.saturating_sub(4).min(96);
        let height = screen.height.saturating_sub(2).min(15);
        let area = Rect { x: screen.x + (screen.width - width) / 2, y: screen.y + (screen.height - height) / 2, width, height };
        f.render_widget(Clear, area);
        let block = Block::new().borders(Borders::ALL).border_style(Style::new().fg(ACCENT)).title(" Instrução ");
        let inner = block.inner(area);
        f.render_widget(block, area);
        let [target, action, text, hint, sends, keys] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Min(3), Constraint::Length(2), Constraint::Length(1), Constraint::Length(1)]).areas(inner);
        let (dim, on) = (Style::new().add_modifier(Modifier::DIM), Style::new().add_modifier(Modifier::BOLD | Modifier::REVERSED));

        let name = if self.task().is_empty() { "a fila inteira" } else { self.task() };
        f.render_widget(
            Line::from(vec![Span::styled(" Alvo  ", dim), Span::raw("‹ "), Span::styled(name.to_string(), Style::new().add_modifier(Modifier::BOLD)), Span::raw(" ›"), Span::styled("   ctrl+t troca", dim)]),
            target,
        );
        let mut chips = vec![Span::styled(" Ação  ", dim)];
        for (i, kind) in self.kinds.iter().enumerate() {
            // a escolhida vai entre colchetes: a marca não depende do destaque do terminal
            let label = kind.label(self.paused);
            chips.push(if i == self.kind { Span::styled(format!("[{label}]"), on) } else { Span::raw(format!(" {label} ")) });
        }
        chips.push(Span::styled("  tab troca", dim));
        f.render_widget(Line::from(chips), action);

        let frame = Block::new().borders(Borders::TOP | Borders::BOTTOM).border_style(dim);
        let field = frame.inner(text);
        f.render_widget(frame, text);
        f.render_widget(&self.text, Rect { x: field.x + 1, width: field.width.saturating_sub(2), ..field });

        f.render_widget(Paragraph::new(format!(" {}", self.hint())).wrap(Wrap { trim: false }), hint);
        let preview = match (self.error.is_empty(), self.command()) {
            (false, _) => Line::styled(format!(" ✗ falta: {}", self.error), Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            (true, Ok(cmd)) => Line::from(vec![Span::styled(" envia: ", dim), Span::styled(cmd.replace('\n', " ⏎ "), Style::new().fg(ACCENT))]),
            (true, Err(missing)) => Line::styled(format!(" falta: {missing}"), dim),
        };
        f.render_widget(preview, sends);
        let stopped = if alive { "" } else { " · ■ motor parado: vale no próximo orq resume" };
        f.render_widget(Line::styled(format!(" enter envia · alt+enter nova linha · esc fecha{stopped}"), dim), keys);
    }
}
