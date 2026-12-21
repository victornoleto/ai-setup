//! Eventos e estado são JSON dinâmico (`serde_json::Value`): estes atalhos dão a leitura tolerante que o
//! formato do run dir pede (campo ausente nunca derruba o journal).
use serde_json::Value;

pub static NULL: Value = Value::Null;

pub fn g<'a>(e: &'a Value, k: &str) -> &'a Value {
    e.get(k).unwrap_or(&NULL)
}

pub fn st<'a>(e: &'a Value, k: &str) -> &'a str {
    g(e, k).as_str().unwrap_or("")
}

pub fn arr<'a>(e: &'a Value, k: &str) -> &'a [Value] {
    g(e, k).as_array().map(|a| a.as_slice()).unwrap_or(&[])
}

pub fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

/// Verdade no sentido do formato: nulo, falso, zero, texto vazio, lista e objeto vazios são "não".
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_none_or(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Valor como texto corrido: campo ausente vira "None" (o journal antigo, em Python, escrevia assim).
pub fn py(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Como `py`, mas nulo e booleano no vocabulário do JSON.
pub fn s(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        other => py(other),
    }
}

/// Os primeiros `n` caracteres (não bytes).
pub fn head(text: &str, n: usize) -> &str {
    match text.char_indices().nth(n) {
        Some((i, _)) => &text[..i],
        None => text,
    }
}

/// Fatia `[a..b]` em caracteres.
pub fn slice(text: &str, a: usize, b: usize) -> &str {
    let start = text.char_indices().nth(a).map_or(text.len(), |(i, _)| i);
    head(&text[start..], b.saturating_sub(a))
}

/// Espaços colapsados e corte em `n` caracteres, com reticências.
pub fn clip(text: &str, n: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= n {
        flat
    } else {
        format!("{}…", head(&flat, n.saturating_sub(1)))
    }
}
