fn main() {
    // A conta de cada papel sai da config da fila. Sem isto, a conta padrão, que roda sem a variável, herdaria a da
    // sessão `claude2` que chamou o orq.
    // SAFETY: primeira linha do processo, antes de existir outra thread.
    unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
    let argv: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(orq::cli::main(&argv));
}
