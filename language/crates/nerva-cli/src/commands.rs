use crate::load::{load, USAGE};
use nerva_diagnostics::Diagnostic;
use nerva_parser::Program;
use std::path::Path;

mod build;
mod check;
mod docs;
mod explain;
mod fetch;
mod format;
mod graph;
mod impact;
mod inspect;
mod new;
mod package;
mod publish;
mod rename;
mod run;
mod test;
mod toolchain;

pub(crate) use fetch::unpack_raw;

/// What every subcommand that loads a program works from.
struct Ctx<'a> {
    args: &'a [String],
    path: &'a str,
    json: bool,
    raw: Program,
    prog: Program,
    diags: Vec<Diagnostic>,
    sources: Vec<(String, String)>,
    failed: bool,
    /// What the checker resolved, with positions (RFC-029); empty when the program did not load.
    refs: nerva_check::Refs,
    /// Files `check` rewrote into canonical form (RFC-030).
    formatted: Vec<String>,
}

pub(crate) fn run(args: Vec<String>) -> i32 {
    if matches!(args.first().map(String::as_str), Some("--version" | "-V")) {
        println!("nerva {}", crate::toolchain::VERSION);
        return 0;
    }
    if args.first().is_some_and(|a| a == "toolchain") {
        return toolchain::run(&args);
    }
    if args.first().is_some_and(|a| a == "docs") {
        return docs::run(&args);
    }
    let (Some(cmd), Some(path)) = (args.first(), args.iter().skip(1).find(|a| !a.starts_with("--"))) else {
        eprintln!("{USAGE}");
        return 2;
    };
    // the launcher already handed over to the pinned toolchain; a project at another path is checked here
    if cmd != "new" && std::env::var_os("NERVA_TOOLCHAIN_ACTIVE").is_none() && Path::new(path).is_dir() {
        match crate::toolchain::read_pin(Path::new(path)) {
            Err(m) => {
                eprintln!("nerva: {m}");
                return 1;
            }
            Ok(Some(p)) if p != crate::toolchain::VERSION => {
                eprintln!("nerva: this project pins nerva {p} (nerva.toml) but this is nerva {}; run it through the launcher with the toolchain installed (nerva toolchain fetch)", crate::toolchain::VERSION);
                return 1;
            }
            Ok(_) => {}
        }
    }
    if args.iter().any(|a| a == "--watch") {
        if cmd != "check" {
            eprintln!("--watch is only supported by check");
            return 2;
        }
        let once: Vec<String> = args.iter().filter(|a| *a != "--watch").cloned().chain(["--read-only".to_string()]).collect();
        crate::watch::watch(Path::new(path), || run(once.clone()));
    }
    match cmd.as_str() {
        "new" => return new::run(path),
        "fetch" => return fetch::run(&args, path),
        _ => {}
    }
    let json = args.iter().any(|a| a == "--format=json");
    let (formatted, write_diags) = if matches!(cmd.as_str(), "check" | "build") && !args.iter().any(|a| a == "--read-only") { crate::load::autoformat(Path::new(path)) } else { (vec![], vec![]) };
    let (raw, mut diags, sources) = load(Path::new(path));
    diags.extend(write_diags);
    let prog = nerva_parser::lower(&raw);
    let mut refs = nerva_check::Refs::default();
    if diags.is_empty() {
        (diags, refs) = nerva_check::check_refs(&prog);
        diags.extend(nerva_check::structure(&raw));
        // warnings in package files are the package's own business
        let ext: std::collections::HashSet<&str> = raw.files.iter().filter(|f| f.external).map(|f| f.name.as_str()).collect();
        diags.retain(|d| d.is_error() || !ext.contains(d.file.as_str()));
    }
    for d in &mut diags {
        let text = sources.iter().find(|(n, _)| *n == d.file).and_then(|(_, t)| t.lines().nth(d.line.saturating_sub(1) as usize));
        if d.source.is_none() {
            d.source = text.map(|t| t.trim_end().to_string());
        }
    }
    let failed = diags.iter().any(|d| d.is_error());
    let c = Ctx { args: &args, path, json, raw, prog, diags, sources, failed, refs, formatted };
    match cmd.as_str() {
        "format" => format::run(c),
        "check" => check::run(c),
        "inspect" => inspect::run(c),
        "explain" => explain::run(c),
        "impact" => impact::run(c),
        "rename" => rename::run(c),
        "graph" => graph::run(c),
        "test" => test::run(c),
        "run" => run::run(c),
        "build" => build::run(c),
        "package" => package::run(c),
        "publish" => publish::run(c),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}
