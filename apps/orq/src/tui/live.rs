//! A coluna "Ao vivo": o que o agente fala, pensa e faz, em frases. Comando cru nunca aparece aqui: quem quer o
//! detalhe técnico abre a aba Stream. Funções puras sobre os registros de `live.jsonl`.
use std::sync::LazyLock;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use regex::Regex;
use serde_json::Value;

use super::markdown::{self, wrap_plain};
use crate::journal::{call_kind, step_label};
use crate::val::{clip, g, slice, st, truthy};
use crate::view::phase_title;

/// O último registro de cada id, na ordem em que as mensagens apareceram.
pub fn fold_messages(records: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for r in records {
        match out.iter_mut().find(|m| st(m, "id") == st(r, "id")) {
            Some(m) => *m = r.clone(),
            None => out.push(r.clone()),
        }
    }
    out
}

/// O que uma ação conta: feita ("leu"), em curso ("lendo") e sobre o quê.
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub past: String,
    pub doing: String,
    pub object: String,
}

fn phrase(past: &str, doing: &str, object: impl Into<String>) -> Phrase {
    Phrase { past: past.into(), doing: doing.into(), object: object.into() }
}

/// Do mais específico para o mais genérico: numa linha com vários comandos, vence o que aparece antes aqui.
static COMMANDS: LazyLock<Vec<(Regex, &str, &str)>> = LazyLock::new(|| {
    [
        (r"^(phpunit|pest|vitest|jest|pytest|playwright test|(cargo|go|bun|artisan|composer) test|(npm|pnpm|yarn)( run)? test|make test|ng test)\b", "rodou os testes", "rodando os testes"),
        (r"^((make|composer|npm run|pnpm|yarn) (check|verify|ci)|\S*verify\.sh)\b", "rodou a verificação do projeto", "rodando a verificação do projeto"),
        (r"^(pint|phpstan|eslint|oxlint|prettier|tsc|ruff|mypy|clippy|cargo (clippy|fmt|check)|vp lint|(npm|pnpm|yarn) run (lint|types|format)|make lint)\b", "conferiu estilo e tipos", "conferindo estilo e tipos"),
        (r"^((npm|pnpm|yarn) run build|cargo build|vite build|ng build|make build)\b", "compilou o projeto", "compilando o projeto"),
        (r"^(composer (install|require|update)|(npm|pnpm|yarn|bun) (i|install|ci|add)|pip3? install|cargo add)\b", "instalou dependências", "instalando dependências"),
        (r"^artisan migrate", "aplicou as migrations", "aplicando as migrations"),
        (r"^(docker|docker-compose)\b", "mexeu nos containers", "mexendo nos containers"),
        (r"^-l\b", "conferiu a sintaxe", "conferindo a sintaxe"),
        (r"^(-r|python3? -c|node -e|artisan tinker)\b", "testou um trecho de código", "testando um trecho de código"),
        (r"^artisan\b", "rodou um comando do projeto", "rodando um comando do projeto"),
        (r"^git (add|rm|mv|restore)\b", "preparou os arquivos para o commit", "preparando os arquivos para o commit"),
        (r"^git\b", "consultou o git", "consultando o git"),
        (r"^(curl|wget)\b", "testou um endereço", "testando um endereço"),
        (r"^(rm|mv|cp|mkdir|touch|chmod|ln)\b", "organizou arquivos", "organizando arquivos"),
        (r"^(cat|ls|head|tail|sed|awk|grep|rg|find|wc|tree|which|stat|jq|diff|sort)\b", "consultou arquivos", "consultando arquivos"),
    ]
    .into_iter()
    .map(|(re, past, doing)| (Regex::new(re).unwrap(), past, doing))
    .collect()
});
/// O que vem antes do comando de verdade: variável de ambiente, `do` de um laço, `npx`, `php artisan`, `vendor/bin/`…
static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s+|[A-Z_][A-Z0-9_]*=\S*\s+|(do|then|time|timeout \S+|npx|bunx|php|sudo|exec|command)\s+|(\./)?(vendor/bin|node_modules/\.bin)/)").unwrap()
});
static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&&|\|\||[;|\n]").unwrap());
static COMMIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bgit (?:-\S+ \S+ )*commit\b(?:[^"']*?-[a-z]*m\s*(?:"([^"$]+)"|'([^']+)'))?"#).unwrap());

fn command(cmd: &str) -> Phrase {
    if let Some(m) = COMMIT.captures(cmd) {
        let message = m.get(1).or(m.get(2)).map_or(String::new(), |t| format!("“{}”", clip(t.as_str(), 90)));
        return phrase("fez um commit", "fazendo um commit", message);
    }
    let parts: Vec<&str> = SPLIT
        .split(cmd)
        .map(|part| {
            let mut part = part;
            while let Some(m) = PREFIX.find(part) {
                part = &part[m.end()..];
            }
            part
        })
        .collect();
    COMMANDS
        .iter()
        .find(|(re, _, _)| parts.iter().any(|p| re.is_match(p)))
        .map_or_else(|| phrase("rodou um comando", "rodando um comando", ""), |(_, past, doing)| phrase(past, doing, ""))
}

pub fn action(beat: &Value) -> Phrase {
    let target = st(beat, "target");
    let file = || target.rsplit('/').next().unwrap_or(target).to_string();
    match st(beat, "tool") {
        "Bash" if truthy(g(beat, "note")) => phrase("", "", clip(st(beat, "note"), 160)),
        "Bash" => command(target),
        "Read" | "read" => phrase("leu", "lendo", file()),
        "Write" | "write" => phrase("escreveu", "escrevendo", file()),
        "Edit" | "edit" | "NotebookEdit" => phrase("editou", "editando", file()),
        "Grep" | "Glob" | "grep" | "glob" => phrase("procurou no código", "procurando no código", ""),
        "Agent" => phrase("pediu a um subagente:", "esperando um subagente:", clip(target, 160)),
        "Skill" => phrase("abriu a skill", "abrindo a skill", target),
        "WebSearch" | "WebFetch" => phrase("pesquisou na web", "pesquisando na web", ""),
        "StructuredOutput" => phrase("entregou o resultado", "entregando o resultado", ""),
        _ => phrase("usou uma ferramenta", "usando uma ferramenta", ""),
    }
}

/// Ações seguidas da mesma forma, numa linha só.
struct Group {
    phrase: Phrase,
    objects: Vec<String>,
    count: usize,
    failed: usize,
}

impl Group {
    fn text(&self) -> String {
        const SHOWN: usize = 4;
        let Phrase { past, .. } = &self.phrase;
        let body = match (past.as_str(), self.objects.len()) {
            ("", _) => self.objects.join(" "),
            (_, 0) if self.count > 1 => format!("{past} ({}×)", self.count),
            (_, 0) => past.clone(),
            (_, 1) => format!("{past} {}{}", self.objects[0], if self.count > 1 { format!(" ({}×)", self.count) } else { String::new() }),
            (_, n) if n <= SHOWN => format!("{past} {n} arquivos: {} e {}", self.objects[..n - 1].join(", "), self.objects[n - 1]),
            (_, n) => format!("{past} {n} arquivos: {} e mais {}", self.objects[..SHOWN - 1].join(", "), n - SHOWN + 1),
        };
        match self.failed {
            0 => body,
            n if n == self.count => format!("{body} — falhou"),
            n => format!("{body} — {n} de {} falharam", self.count),
        }
    }

    /// Ação genérica, sem arquivo nem descrição: divide a linha com as vizinhas.
    fn plain(&self) -> bool {
        self.failed == 0 && self.objects.is_empty()
    }
}

/// A ação que ainda não terminou: a última sem resultado. → (o registro dela)
pub fn running(beats: &[Value]) -> Option<&Value> {
    let mut open: Vec<&Value> = Vec::new();
    for b in beats {
        match st(b, "kind") {
            "act" => open.push(b),
            "done" | "fail" => settle(&mut open, st(b, "id")),
            _ => open.clear(), // o agente voltou a falar: nada mais está em curso
        }
    }
    open.last().copied()
}

fn settle(open: &mut Vec<&Value>, id: &str) {
    match open.iter().position(|a| !id.is_empty() && st(a, "id") == id) {
        Some(at) => drop(open.remove(at)),
        None if id.is_empty() => drop(open.pop()),
        None => {}
    }
}

/// "Execução · ciclo 1" para o nome de uma chamada ("exec-1-101500").
pub fn call_title(name: &str) -> String {
    let (kind, cycle) = call_kind(name);
    match kind.as_str() {
        "plan" | "exec" | "review" => phase_title(&kind, cycle.unwrap_or(1)),
        _ => {
            let label = step_label(&kind, cycle);
            let mut chars = label.chars();
            chars.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + chars.as_str())
        }
    }
}

fn dim() -> Style {
    Style::new().add_modifier(Modifier::DIM)
}

/// Os registros como texto: a fala em destaque, o pensamento recuado e apagado, as ações agrupadas. A ação em
/// curso fica fora: o painel a mostra na última linha, com o relógio.
pub fn lines(beats: &[Value], width: usize) -> Vec<Line<'static>> {
    let current = running(beats).map(|b| b as *const Value);
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut group: Option<Group> = None;
    let mut ids: Vec<String> = Vec::new(); // as ações do grupo aberto
    let time = |ts: &str| slice(ts, 11, 19).to_string();
    let put = |text: String, failed: bool, out: &mut Vec<Line<'static>>| {
        for (n, row) in wrap_plain(&text, width.saturating_sub(4).max(1)).into_iter().enumerate() {
            let mark = if n > 0 { "    " } else if failed { "  ✗ " } else { "  · " };
            out.push(Line::styled(format!("{mark}{row}"), if failed { Style::new() } else { dim() }));
        }
    };
    let mut plain: Vec<(String, usize)> = Vec::new(); // ações genéricas seguidas, à espera da linha delas
    // `end`: o que vem depois não é ação, e a linha das genéricas fecha
    let mut flush = |group: &mut Option<Group>, out: &mut Vec<Line<'static>>, end: bool| {
        let done = group.take();
        if let Some(done) = done.as_ref().filter(|g| g.plain()) {
            match plain.iter_mut().find(|(what, _)| *what == done.phrase.past) {
                Some((_, n)) => *n += done.count,
                None => plain.push((done.phrase.past.clone(), done.count)),
            }
        }
        let rest = done.filter(|g| !g.plain());
        if !plain.is_empty() && (end || rest.is_some()) {
            let all: Vec<String> = plain.drain(..).map(|(what, n)| if n > 1 { format!("{what} ({n}×)") } else { what }).collect();
            put(all.join(", "), false, out);
        }
        if let Some(done) = rest {
            put(done.text(), done.failed > 0, out);
        }
    };
    let mut last_time = String::new();
    for b in beats {
        let kind = st(b, "kind");
        match kind {
            "act" => {
                if current == Some(b as *const Value) {
                    continue;
                }
                let p = action(b);
                let same = group.as_ref().is_some_and(|g| !p.past.is_empty() && g.phrase.past == p.past && g.phrase.object.is_empty() == p.object.is_empty()
                    && !matches!(p.past.as_str(), "fez um commit" | "pediu a um subagente:" | "abriu a skill"));
                if !same {
                    flush(&mut group, &mut out, false);
                    ids.clear();
                    group = Some(Group { phrase: p.clone(), objects: Vec::new(), count: 0, failed: 0 });
                }
                if let Some(g) = group.as_mut() {
                    g.count += 1;
                    if !p.object.is_empty() && !g.objects.contains(&p.object) {
                        g.objects.push(p.object);
                    }
                }
                ids.push(st(b, "id").to_string());
            }
            "fail" => {
                let id = st(b, "id");
                if let Some(g) = group.as_mut().filter(|_| id.is_empty() || ids.iter().any(|i| i == id)) {
                    g.failed = (g.failed + 1).min(g.count);
                }
            }
            "call" | "say" | "think" => {
                flush(&mut group, &mut out, true);
                if !out.is_empty() {
                    out.push(Line::default());
                }
                let at = time(st(b, "ts"));
                if kind == "call" {
                    let head = format!("── {} · {at} ", call_title(st(b, "call")));
                    let fill = "─".repeat(width.saturating_sub(head.chars().count()));
                    out.push(Line::styled(clip_line(&format!("{head}{fill}"), width), Style::new().add_modifier(Modifier::BOLD)));
                    last_time.clear();
                    continue;
                }
                if at != last_time || kind == "think" {
                    out.push(Line::styled(if kind == "think" { format!("{at}  pensando") } else { at.clone() }, dim()));
                    last_time = at;
                }
                if kind == "say" {
                    out.extend(markdown::render(st(b, "text"), width));
                } else {
                    for mut line in markdown::render(st(b, "text"), width.saturating_sub(2).max(1)) {
                        line.spans.insert(0, Span::raw("  "));
                        out.push(line.style(dim().add_modifier(Modifier::ITALIC)));
                    }
                }
            }
            _ => {}
        }
    }
    flush(&mut group, &mut out, true);
    out
}

fn clip_line(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}
