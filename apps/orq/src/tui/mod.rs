//! Painel do orq no terminal. Lê o run dir e escreve só na inbox.jsonl: fechar o painel não mexe na execução
//! (`orq attach` reabre).
pub mod app;
pub mod compose;
pub mod markdown;
pub mod model;
