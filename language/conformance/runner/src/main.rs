use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |p: &str, d: &str| PathBuf::from(args.iter().find_map(|a| a.strip_prefix(p)).unwrap_or(d));
    let s = nerva_conformance::run_suite(&flag("--compiler=", "target/debug/nerva"), &flag("--cases=", "conformance/cases"));
    s.failed.iter().for_each(|f| eprintln!("FAIL {f}"));
    println!("{} cases, {} failed", s.total, s.failed.len());
    std::process::exit(!s.failed.is_empty() as i32);
}
