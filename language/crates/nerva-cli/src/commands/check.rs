use crate::ir::ir;
use crate::load::{unused_dependencies, user_files};
use crate::output::emit;
use nerva_diagnostics::Diagnostic;
use nerva_parser::AST_VERSION;
use serde_json::json;
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, raw, prog, sources, mut diags, formatted, placement, .. } = c;
    let flag = |p: &str| args.iter().find_map(|a| a.strip_prefix(p).map(String::from));
    // canonical formatting is an error (RFC-023), reported once per file
    if args.iter().any(|a| a == "--read-only") {
        let (inputs, _) = crate::load::read_inputs(std::path::Path::new(path));
        for (name, _) in crate::load::canonical_all(&inputs) {
            diags.push(Diagnostic::error("E0901", &name, 1, 1, "file is not canonically formatted").fix("run `nerva check <path>` (rewrites)"));
        }
    }
    for (name, src) in &sources {
        diags.extend(nerva_fmt::comment_scope(name, src));
    }
    diags.extend(unused_dependencies(std::path::Path::new(path), &prog));
    if let Some(changed) = flag("--changed=") {
        // only report on what the change can affect; an unknown symbol widens to everything
        let changed: Vec<String> = changed.split(',').filter(|s| !s.is_empty()).map(String::from).collect();
        if let Some(files) = nerva_check::graph::affected_files(&user_files(&prog), &changed) {
            diags.retain(|d| files.contains(&d.file));
        }
    }
    let failed = diags.iter().any(|d| d.is_error());
    let dump = flag("--dump=");
    let result = match (failed, dump.as_deref()) {
        (false, Some("ast")) => Some(json!({ "ast_version": AST_VERSION, "files": raw.files.iter().filter(|f| !f.external).collect::<Vec<_>>() })),
        (false, Some("ir")) => Some(ir(&prog.files.iter().filter(|f| !f.external).collect::<Vec<_>>())),
        _ => None,
    };
    let result = match result {
        Some(serde_json::Value::Object(mut o)) if !formatted.is_empty() => {
            o.insert("formatted".into(), json!(formatted));
            Some(serde_json::Value::Object(o))
        }
        None if json && !formatted.is_empty() => Some(json!({ "formatted": formatted })),
        r => r,
    };
    let result = match (&placement, result) {
        (Some(p), Some(serde_json::Value::Object(mut o))) if json => {
            o.insert("placement".into(), p.to_json());
            Some(serde_json::Value::Object(o))
        }
        (Some(p), None) if json => Some(json!({ "placement": p.to_json() })),
        (_, r) => r,
    };
    if !json && !formatted.is_empty() {
        eprintln!("formatted: {}", formatted.join(", "));
    }
    if let (false, Some(p)) = (json, &placement) {
        for m in &p.moves {
            if p.dry_run { println!("move {} -> {}", m.from, m.to) } else { eprintln!("moved: {} -> {}", m.from, m.to) }
        }
        if p.dry_run {
            p.edits.iter().for_each(|e| println!("{}:{}:{}: {} -> {} (import)", e.file, e.line, e.col, e.before, e.after));
        }
    }
    emit(json, diags, result);
    failed as i32
}
