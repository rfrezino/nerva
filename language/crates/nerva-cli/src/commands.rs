use crate::load::{load, USAGE};
use nerva_diagnostics::Diagnostic;
use nerva_parser::Program;
use std::path::Path;

mod solution;
mod build;
mod check;
mod definition;
mod docs;
mod explain;
mod fetch;
mod graph;
mod help;
mod impact;
mod inspect;
mod new;
mod package;
mod place;
mod publish;
mod registries;
mod change;
mod rename;
mod review;
mod run;
mod test;
mod toolchain;
mod routes;
mod usecases;

pub(crate) use fetch::{download_matching, fetch_into, locked_parts, unpack_raw};
pub(crate) use package::read_pkg;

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
    /// What `check` placed or refused to place (RFC-038 D8); `None` when nothing was misplaced.
    placement: Option<place::Placement>,
}

/// The raw and lowered programs, diagnostics, sources and reference table of one analysis.
type Analysed = (Program, Program, Vec<Diagnostic>, Vec<(String, String)>, nerva_check::Refs);

/// Loads, lowers and checks a project: the raw and lowered programs, diagnostics, sources and reference table.
fn analyse(path: &str, write_diags: Vec<Diagnostic>) -> Analysed {
    let (raw, mut diags, sources) = load(Path::new(path));
    diags.extend(write_diags);
    let mut out = analyse_parsed(raw, diags, sources);
    // E0519 needs the manifest, which a parsed program does not carry
    let own_package = crate::project::project_type(Path::new(path)).is_ok_and(crate::project::is_exporting_package);
    let mut exports = nerva_check::package_exports(&out.0, own_package);
    for d in &mut exports {
        d.source = out.3.iter().find(|(n, _)| *n == d.file).and_then(|(_, t)| t.lines().nth(d.line.saturating_sub(1) as usize)).map(|t| t.trim_end().to_string());
    }
    out.2.extend(exports);
    // E0622: a slot of the solution this app came from, with no class of its own; it replaces the E0102 the bind to that class gives
    let (slot_list, is_app) = crate::project::slots(Path::new(path));
    let lost: Vec<String> = crate::project::solution_usages(Path::new(path)).into_iter().filter_map(|(_, u)| u.err()).collect();
    for m in &lost {
        out.2.push(nerva_diagnostics::Diagnostic::error("E0628", "nerva.toml", 1, 1, m.clone()).fix("run `nerva fetch <path>` to restore the solution, or `nerva solution detach <name> <path>` to stop being based on it"));
    }
    out.2.extend(crate::solution::checks::checks(Path::new(path), &out.0));
    let slots = nerva_check::slots(&out.0, &slot_list, is_app);
    // a contract slot nobody fills also leaves the bind to its class (E0102, an unknown `infra.<class>` module) and the contract's binding (E0601) open
    let open_contracts: Vec<&str> = slot_list.iter().filter_map(|s| match s {
        nerva_check::Slot::Contract { contract, class, .. } if slots.iter().any(|d| d.code == "E0622" && d.symbol.as_deref() == Some(class.as_str())) => Some(contract.as_str()),
        _ => None,
    }).collect();
    out.2.retain(|d| !slots.iter().filter_map(|s| s.symbol.as_deref()).any(|c| match d.code.as_str() {
        "E0102" => d.symbol.as_deref() == Some(c),
        // a usecase slot that is not written also leaves the host's import and call of it unresolved
        "E0101" => d.message.contains(&format!("`{c}.")) || d.message.contains(&format!("usecase.{}`", nerva_check::snake_case(c))) || d.message.contains(&format!("infra.{}`", nerva_check::snake_case(c))),
        _ => false,
    }) && !(d.code == "E0601" && open_contracts.iter().any(|c| d.message.contains(&format!("`{c}`")))));
    // without the solution its slots are unknown: E0628 says so, and the slot errors would only repeat it wrongly
    out.2.extend(slots.into_iter().filter(|d| lost.is_empty() || !matches!(d.code.as_str(), "E0622" | "E0626" | "E0627")));
    if !out.2.iter().any(|d| d.is_error()) {
        let mut hygiene = nerva_check::hygiene(&out.0, &out.4, own_package);
        for d in &mut hygiene {
            d.source = out.3.iter().find(|(n, _)| *n == d.file).and_then(|(_, t)| t.lines().nth(d.line.saturating_sub(1) as usize)).map(|t| t.trim_end().to_string());
        }
        out.2.extend(hygiene);
    }
    out
}

/// The checking half of `analyse`, for a program that is already parsed (the base of `review` is built in memory).
fn analyse_parsed(raw: Program, mut diags: Vec<Diagnostic>, sources: Vec<(String, String)>) -> Analysed {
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
    (raw, prog, diags, sources, refs)
}

const MISPLACED: [&str; 2] = ["E0510", "E0520"];

/// `check` is the one "make it ready to ship" command: it moves misplaced files (RFC-038 D8) and reloads, or
/// says in the surviving diagnostics why it did not.
fn place_files(path: &str, args: &[String], analysed: &mut Analysed, formatted: &mut [String]) -> Option<place::Placement> {
    let (raw, _, diags, sources, refs) = (&analysed.0, &analysed.1, &analysed.2, &analysed.3, &analysed.4);
    if !diags.iter().any(|d| MISPLACED.contains(&d.code.as_str())) {
        return None;
    }
    let dry = args.iter().any(|a| a == "--dry-run");
    let is_dir = Path::new(path).is_dir();
    let other_errors = diags.iter().any(|d| d.is_error() && !MISPLACED.contains(&d.code.as_str()));
    let mut p = if is_dir {
        place::run(Path::new(path), refs, raw, sources, dry, other_errors.then_some("the project has other errors"), &nerva_check::folder_of)
    } else {
        place::Placement { dry_run: dry, ..Default::default() }
    };
    let ext: std::collections::HashSet<&str> = raw.files.iter().filter(|f| f.external).map(|f| f.name.as_str()).collect();
    let moved = !dry && !p.moves.is_empty();
    // what is left of E0510 says why the file stayed
    let note = |d: &Diagnostic, p: &place::Placement| -> Option<String> {
        if !MISPLACED.contains(&d.code.as_str()) || (dry && p.moved(&d.file).is_some()) {
            return None;
        }
        if let Some(r) = p.refused.iter().find(|r| r.file == d.file) {
            return Some(r.reason.clone());
        }
        if ext.contains(d.file.as_str()) {
            return Some("a package file is not the application's to move".into());
        }
        (!is_dir).then(|| "a single file has no project folder: run `nerva check` on the project folder".into())
    };
    if moved {
        for f in formatted.iter_mut() {
            if let Some(to) = p.moved(f) {
                *f = to.to_string();
            }
        }
        *analysed = analyse(path, vec![]);
    } else {
        for d in analysed.2.iter_mut() {
            if let Some(why) = note(d, &p) {
                d.suggested_fix = Some(format!("not moved: {why}"));
            }
        }
        if !is_dir {
            p.refused = analysed.2.iter().filter_map(|d| note(d, &p).map(|why| place::Refusal { file: d.file.clone(), reason: why })).collect();
        }
    }
    (!p.is_empty()).then_some(p)
}

pub(crate) fn run(args: Vec<String>) -> i32 {
    if matches!(args.first().map(String::as_str), Some("--version" | "-V")) {
        println!("nerva {}", crate::toolchain::VERSION);
        return 0;
    }
    if help::wanted(&args) {
        return help::run();
    }
    if args.first().is_some_and(|a| a == "toolchain") {
        return toolchain::run(&args);
    }
    if args.first().is_some_and(|a| matches!(a.as_str(), "registry" | "login" | "logout")) {
        return registries::run(&args);
    }
    if args.first().is_some_and(|a| a == "solution") {
        return solution::run(&args);
    }
    if args.first().is_some_and(|a| a == "docs") {
        return docs::run(&args);
    }
    // the value after `--from <ref>` is not the project path
    let from_values: Vec<usize> = args.iter().enumerate().filter(|(_, a)| *a == "--from").map(|(i, _)| i + 1).collect();
    let (Some(cmd), Some(path)) = (args.first(), args.iter().enumerate().skip(1).find(|(i, a)| !a.starts_with("--") && !from_values.contains(i)).map(|(_, a)| a)) else {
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
    if cmd != "new" && Path::new(path).is_dir() {
        if let Err(m) = crate::project::project_type(Path::new(path)) {
            eprintln!("nerva: {m}");
            return 2;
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
        "new" if args.iter().any(|a| a == "--from" || a.starts_with("--from=")) => return new::run_from(path, &args),
        "new" => return new::run(path, args.iter().any(|a| a == "--service")),
        "fetch" => return fetch::run(&args, path),
        // layout and argument names only: nothing is checked, imported or moved
        "fmt" => {
            let (done, diags) = crate::load::autoformat(Path::new(path));
            diags.iter().for_each(|d| eprintln!("{}: {}", d.file, d.message));
            println!("formatted: {}", if done.is_empty() { "nothing to do".to_string() } else { done.join(", ") });
            return i32::from(!diags.is_empty());
        }
        _ => {}
    }
    let json = args.iter().any(|a| a == "--format=json");
    let read_only = args.iter().any(|a| a == "--read-only");
    let dry_check = cmd == "check" && args.iter().any(|a| a == "--dry-run");
    let (mut formatted, write_diags) = if matches!(cmd.as_str(), "check" | "build") && !read_only && !dry_check { crate::load::autoformat(Path::new(path)) } else { (vec![], vec![]) };
    let mut analysed = analyse(path, write_diags);
    // RFC-048: `check` and `build` also write the imports the compiler already names, then format and look again (a fix can expose the next)
    if matches!(cmd.as_str(), "check" | "build") && !read_only && !dry_check {
        for _ in 0..3 {
            let notes = crate::load::fix_imports(Path::new(path), &analysed.2);
            if notes.is_empty() {
                break;
            }
            formatted.extend(crate::load::autoformat(Path::new(path)).0);
            eprintln!("imports: {}", notes.join("; "));
            analysed = analyse(path, vec![]);
        }
    }
    // functions named in PascalCase or camelCase are renamed to snake_case, then the files are laid out again
    if matches!(cmd.as_str(), "check" | "build") && !read_only && !dry_check {
        let renamed = crate::load::fix_names(Path::new(path), &analysed.2);
        if !renamed.is_empty() {
            formatted.extend(crate::load::autoformat(Path::new(path)).0);
            eprintln!("renamed: {}", renamed.join("; "));
            analysed = analyse(path, vec![]);
        }
    }
    let placement = if cmd == "check" && !read_only { place_files(path, &args, &mut analysed, &mut formatted) } else { None };
    let (raw, prog, diags, sources, refs) = analysed;
    let failed = diags.iter().any(|d| d.is_error());
    let c = Ctx { args: &args, path, json, raw, prog, diags, sources, failed, refs, formatted, placement };
    match cmd.as_str() {
        "check" => check::run(c),
        "inspect" => inspect::run(c),
        "explain" => explain::run(c),
        "definition" => definition::run(c),
        "impact" => impact::run(c),
        "rename" => rename::run(c),
        "add-param" | "remove-param" | "add-field" | "remove-field" | "remove" => change::run(c),
        "graph" => graph::run(c),
        "test" => test::run(c),
        "run" => run::run(c),
        "build" => build::run(c),
        "package" => package::run(c),
        "publish" => publish::run(c),
        "review" => review::run(c),
        "usecases" => usecases::run(c),
        "routes" => routes::run(c),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}
