//! Prompts, schemas e modelos de fila: embutidos no binário; uma pasta em `ORQ_HOME` os sobrescreve.
use std::collections::HashMap;

use anyhow::{Context, Result, anyhow};
use serde_json::Value;

use crate::config::orq_home;

macro_rules! embedded {
    ($($name:literal),* $(,)?) => {
        fn embedded(name: &str) -> Option<&'static str> {
            match name {
                $($name => Some(include_str!(concat!("../", $name))),)*
                _ => None,
            }
        }
    };
}

embedded!(
    "prompts/_base.md", "prompts/clean.md", "prompts/exec_answers.md", "prompts/execute.md", "prompts/fix.md",
    "prompts/intervene.md", "prompts/operator.md", "prompts/plan_draft.md", "prompts/plan.md",
    "prompts/plan_revalidate.md", "prompts/plan_update.md", "prompts/resolve.md", "prompts/review.md",
    "prompts/summary.md", "prompts/takeover.md", "prompts/tiebreak.md", "prompts/vote.md",
    "prompts/narrate.md", "prompts/refine.md",
    "schemas/ask.json", "schemas/execute.json", "schemas/operator.json", "schemas/plan.json",
    "schemas/resolve.json", "schemas/review.json", "schemas/summary.json", "schemas/vote.json",
    "schemas/narrate.json",
    "defaults/orq.toml", "defaults/regras.md",
);

pub fn read(name: &str) -> Result<String> {
    if let Some(text) = orq_home().and_then(|home| std::fs::read_to_string(home.join(name)).ok()) {
        return Ok(text);
    }
    embedded(name).map(str::to_string).ok_or_else(|| anyhow!("arquivo do orq não encontrado: {name}"))
}

/// Troca {{KEY}} pelo valor, literal.
pub fn render(template: &str, kv: &[(&str, String)]) -> String {
    let map: HashMap<&str, &str> = kv.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    // uma passada só: o valor de uma chave nunca é reinterpretado como marcador
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("}}").and_then(|end| map.get(&after[..end]).map(|v| (end, *v))) {
            Some((end, value)) => {
                out.push_str(value);
                rest = &after[end + 2..];
            }
            None => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn prompt(name: &str, kv: &[(&str, String)]) -> Result<String> {
    let text = render(&read(&format!("prompts/{name}.md"))?, kv);
    Ok(format!("{}\n", text.trim_end_matches('\n')))
}

pub fn schema(name: &str) -> Result<Value> {
    serde_json::from_str(&read(&format!("schemas/{name}.json"))?).with_context(|| format!("schema {name} inválido"))
}
