//! Markdown → linhas do terminal, já quebradas na largura: títulos, listas, citação, tabela, bloco de código e
//! ênfase. Renderizador próprio sobre o `pulldown-cmark`: o que os modelos escrevem em plano, decisões, resumo e
//! journal cabe nesse subconjunto.
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub const ACCENT: Color = Color::Cyan;

fn dim() -> Style {
    Style::new().add_modifier(Modifier::DIM)
}

type Piece = (String, Style);

/// Quebra `pieces` em linhas de até `width` colunas, nos espaços; palavra maior que a linha é cortada.
pub fn wrap(pieces: &[Piece], width: usize) -> Vec<Vec<Piece>> {
    let width = width.max(1);
    let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
    let mut used = 0;
    let push = |lines: &mut Vec<Vec<Piece>>, text: &str, style: Style| match lines.last_mut().unwrap().last_mut() {
        Some((last, s)) if *s == style => last.push_str(text),
        _ => lines.last_mut().unwrap().push((text.to_string(), style)),
    };
    for (text, style) in pieces {
        for (n, segment) in text.split('\n').enumerate() {
            if n > 0 {
                lines.push(Vec::new());
                used = 0;
            }
            let mut rest = segment;
            while !rest.is_empty() {
                let space = rest.starts_with(' ');
                let end = rest.find(|c: char| (c == ' ') != space).unwrap_or(rest.len());
                let (token, tail) = rest.split_at(end);
                rest = tail;
                let w = token.width();
                if space {
                    if used > 0 && used + w < width {
                        push(&mut lines, token, *style);
                        used += w;
                    }
                    continue;
                }
                if used > 0 && used + w > width {
                    lines.push(Vec::new());
                    used = 0;
                }
                if w <= width {
                    push(&mut lines, token, *style);
                    used += w;
                    continue;
                }
                for c in token.chars() {
                    let cw = c.width().unwrap_or(0);
                    if used + cw > width {
                        lines.push(Vec::new());
                        used = 0;
                    }
                    push(&mut lines, c.encode_utf8(&mut [0; 4]), *style);
                    used += cw;
                }
            }
        }
    }
    for line in &mut lines {
        // o espaço que sobrou no fim de uma linha quebrada
        if let Some((last, _)) = line.last_mut() {
            let kept = last.trim_end_matches(' ').len();
            last.truncate(kept);
        }
    }
    lines
}

/// Texto sem formatação, quebrado na largura (stream, linhas de evento).
pub fn wrap_plain(text: &str, width: usize) -> Vec<String> {
    wrap(&[(text.to_string(), Style::new())], width).into_iter().map(|l| l.into_iter().map(|(t, _)| t).collect()).collect()
}

fn to_line(prefix: &[Piece], body: Vec<Piece>) -> Line<'static> {
    Line::from(prefix.iter().cloned().chain(body).map(|(t, s)| Span::styled(t, s)).collect::<Vec<_>>())
}

#[derive(Default)]
struct Renderer {
    width: usize,
    out: Vec<Line<'static>>,
    inline: Vec<Piece>,
    bold: u32,
    italic: u32,
    strike: u32,
    link: Vec<String>,
    heading: Option<HeadingLevel>,
    quote: usize,
    /// Um nível por lista aberta: o próximo número, ou None em lista com marcador.
    lists: Vec<Option<u64>>,
    /// Marcador do item que ainda não imprimiu a primeira linha.
    marker: Option<String>,
    code: Option<String>,
    table: Vec<Vec<String>>,
    cell: Option<String>,
    row: Vec<String>,
    /// Quantas linhas havia logo depois do último título.
    after_heading: usize,
}

impl Renderer {
    fn style(&self) -> Style {
        let mut s = Style::new();
        if self.bold > 0 {
            s = s.add_modifier(Modifier::BOLD);
        }
        if self.italic > 0 {
            s = s.add_modifier(Modifier::ITALIC);
        }
        if self.strike > 0 {
            s = s.add_modifier(Modifier::CROSSED_OUT);
        }
        match self.heading {
            Some(HeadingLevel::H1) => s.fg(ACCENT).add_modifier(Modifier::BOLD),
            Some(HeadingLevel::H2) => s.add_modifier(Modifier::BOLD),
            Some(_) => s.add_modifier(Modifier::BOLD | Modifier::ITALIC),
            None => s,
        }
    }

    fn text(&mut self, text: &str, style: Style) {
        match self.cell.as_mut() {
            Some(cell) => cell.push_str(text),
            None => self.inline.push((text.to_string(), style)),
        }
    }

    /// Recuo da linha: citação e lista. `first` usa o marcador pendente do item.
    fn prefix(&mut self, first: bool) -> Vec<Piece> {
        let mut p: Vec<Piece> = (0..self.quote).map(|_| ("│ ".to_string(), dim())).collect();
        let depth = self.lists.len();
        if depth > 0 {
            p.push(("  ".repeat(depth - 1), Style::new()));
            match self.marker.take().filter(|_| first) {
                Some(marker) => p.push((marker, dim())),
                None => p.push(("  ".to_string(), Style::new())),
            }
        }
        p
    }

    fn blank(&mut self) {
        // mais espaço acima do título que abaixo: o texto encosta no título dele
        if self.out.len() != self.after_heading && self.out.last().is_some_and(|l| l.width() > 0) {
            self.out.push(Line::default());
        }
    }

    fn flush(&mut self) {
        let pieces = std::mem::take(&mut self.inline);
        if pieces.iter().all(|(t, _)| t.trim().is_empty()) {
            return;
        }
        let first = self.prefix(true);
        let rest: Vec<Piece> = first.iter().map(|(t, s)| (" ".repeat(t.width()), *s)).collect();
        let rest: Vec<Piece> = rest.into_iter().enumerate().map(|(i, p)| if i < self.quote { first[i].clone() } else { p }).collect();
        let room = self.width.saturating_sub(first.iter().map(|(t, _)| t.width()).sum());
        for (n, line) in wrap(&pieces, room.max(8)).into_iter().enumerate() {
            self.out.push(to_line(if n == 0 { &first } else { &rest }, line));
        }
    }

    fn code_block(&mut self, code: &str) {
        let prefix = self.prefix(true);
        let room = self.width.saturating_sub(prefix.iter().map(|(t, _)| t.width()).sum::<usize>() + 2).max(8);
        for raw in code.trim_end_matches('\n').split('\n') {
            let raw = raw.replace('\t', "    ");
            let mut rows = Vec::new();
            let mut row = String::new();
            for c in raw.chars() {
                if row.width() + c.width().unwrap_or(0) > room {
                    rows.push(std::mem::take(&mut row));
                }
                row.push(c);
            }
            rows.push(row);
            for row in rows {
                let mut p = prefix.clone();
                p.push(("▏ ".to_string(), dim()));
                self.out.push(to_line(&p, vec![(row, Style::new().fg(ACCENT))]));
            }
        }
    }

    fn table(&mut self) {
        let rows = std::mem::take(&mut self.table);
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        let mut widths: Vec<usize> = (0..cols).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|s| s.width()).max().unwrap_or(0).max(3)).collect();
        let room = self.width.saturating_sub(3 * (cols - 1)).max(cols * 3);
        while widths.iter().sum::<usize>() > room {
            let widest = (0..cols).max_by_key(|&c| widths[c]).unwrap();
            if widths[widest] <= 3 {
                break;
            }
            widths[widest] -= 1;
        }
        for (n, row) in rows.iter().enumerate() {
            let cells: Vec<Vec<String>> = (0..cols).map(|c| wrap_plain(row.get(c).map_or("", String::as_str), widths[c])).collect();
            let style = if n == 0 { Style::new().add_modifier(Modifier::BOLD) } else { Style::new() };
            for h in 0..cells.iter().map(Vec::len).max().unwrap_or(1) {
                let mut spans = Vec::new();
                for (c, cell) in cells.iter().enumerate() {
                    if c > 0 {
                        spans.push(Span::styled(" │ ", dim()));
                    }
                    let text = cell.get(h).map_or("", String::as_str);
                    spans.push(Span::styled(format!("{text}{}", " ".repeat(widths[c].saturating_sub(text.width()))), style));
                }
                self.out.push(Line::from(spans));
            }
            if n == 0 {
                let rule: Vec<String> = widths.iter().map(|w| "─".repeat(*w)).collect();
                self.out.push(Line::styled(rule.join("─┼─"), dim()));
            }
        }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    self.blank();
                    self.heading = Some(level);
                }
                Tag::BlockQuote(_) => {
                    self.blank();
                    self.quote += 1;
                }
                Tag::List(start) => {
                    self.flush();
                    if self.lists.is_empty() {
                        self.blank();
                    }
                    self.lists.push(start);
                }
                Tag::Item => {
                    self.flush();
                    self.marker = Some(match self.lists.last_mut() {
                        Some(Some(n)) => {
                            *n += 1;
                            format!("{}. ", *n - 1)
                        }
                        _ => "• ".to_string(),
                    });
                }
                Tag::CodeBlock(_) => {
                    self.flush();
                    self.blank();
                    self.code = Some(String::new());
                }
                Tag::Table(_) => {
                    self.flush();
                    self.blank();
                }
                Tag::TableCell => self.cell = Some(String::new()),
                Tag::Strong => self.bold += 1,
                Tag::Emphasis => self.italic += 1,
                Tag::Strikethrough => self.strike += 1,
                Tag::Link { dest_url, .. } => self.link.push(dest_url.to_string()),
                Tag::Paragraph if self.lists.is_empty() => self.blank(),
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Heading(_) => {
                    self.flush();
                    self.heading = None;
                    self.after_heading = self.out.len();
                }
                TagEnd::Paragraph => self.flush(),
                TagEnd::BlockQuote(_) => {
                    self.flush();
                    self.quote = self.quote.saturating_sub(1);
                }
                TagEnd::Item => {
                    self.flush();
                    self.marker = None;
                }
                TagEnd::List(_) => {
                    self.lists.pop();
                }
                TagEnd::CodeBlock => {
                    let code = self.code.take().unwrap_or_default();
                    self.code_block(&code);
                }
                TagEnd::TableCell => {
                    let cell = self.cell.take().unwrap_or_default();
                    self.row.push(cell);
                }
                TagEnd::TableHead | TagEnd::TableRow => {
                    let row = std::mem::take(&mut self.row);
                    self.table.push(row);
                }
                TagEnd::Table => self.table(),
                TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
                TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
                TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
                TagEnd::Link => {
                    let url = self.link.pop().unwrap_or_default();
                    let shown = self.inline.last().is_some_and(|(t, _)| t.contains(&url));
                    if !url.is_empty() && !shown && self.cell.is_none() {
                        self.inline.push((format!(" ({url})"), dim()));
                    }
                }
                _ => {}
            },
            Event::Text(text) => match self.code.as_mut() {
                Some(code) => code.push_str(&text),
                None => self.text(&text, self.style()),
            },
            Event::Code(code) => self.text(&code, self.style().fg(ACCENT)),
            Event::Html(html) | Event::InlineHtml(html) => self.text(&html, self.style()),
            Event::SoftBreak => self.text(" ", self.style()),
            Event::HardBreak => self.text("\n", self.style()),
            Event::Rule => {
                self.flush();
                self.blank();
                self.out.push(Line::styled("─".repeat(self.width.min(40)), dim()));
            }
            Event::TaskListMarker(done) => self.text(if done { "☑ " } else { "☐ " }, self.style()),
            _ => {}
        }
    }
}

pub fn render(markdown: &str, width: usize) -> Vec<Line<'static>> {
    let mut r = Renderer { width: width.max(10), ..Default::default() };
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS) {
        r.event(event);
    }
    r.flush();
    r.out
}
