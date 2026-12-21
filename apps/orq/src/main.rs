fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "_journal" {
        let ev = orq::store::read_jsonl(std::path::Path::new(&args[2]));
        print!("{}", orq::journal::render(&ev));
        for t in ev.iter().filter(|e| e["type"] == "task_start").filter_map(|e| e["task"].as_str()) {
            print!("\x00{}", orq::journal::render_task(&ev, t));
        }
        print!("\x00{}", orq::journal::render_review(&ev));
        return;
    }
    eprintln!("orq (Rust): o motor ainda não foi portado; use o orq em Python.");
    std::process::exit(1);
}
