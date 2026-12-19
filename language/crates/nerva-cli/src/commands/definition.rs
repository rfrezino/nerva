use super::Ctx;
use crate::output::emit;
use serde_json::json;
use std::path::{Path, PathBuf};

/// `nerva definition <path> <symbol>`: where a symbol is declared, as a file on disk (for an editor's "go to definition").
/// Own files and package files point at their real path; a standard module has no file, so its source is written once
/// to `~/.nerva/std/` and that copy is named.
pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, refs, .. } = c;
    let Some(sym) = args.iter().skip(1).filter(|a| !a.starts_with("--")).nth(1).cloned() else {
        eprintln!("definition needs <path> <symbol>");
        return 2;
    };
    let keys = refs.resolve(&sym);
    // an own declaration first, then the contract's operation before an implementation of it
    let pick = keys.iter().min_by_key(|k| (refs.decls[*k].external, k.starts_with("impl:") || k.starts_with("fn:") && refs.decls[*k].external));
    let Some(d) = pick.map(|k| &refs.decls[k]) else {
        eprintln!("no declaration named {sym}");
        return 1;
    };
    // an operation is declared by its contract and again by each implementation: the contract's line is the definition
    let site = d.sites.iter().find(|s| !s.file.contains("infra/")).unwrap_or(&d.sites[0]);
    let Some(file) = on_disk(Path::new(path), &site.file, d.external) else {
        eprintln!("{} has no source file", site.file);
        return 1;
    };
    emit(true, vec![], Some(json!({"symbol": sym, "file": file, "line": site.line, "col": site.col, "external": d.external})));
    0
}

fn on_disk(root: &Path, name: &str, external: bool) -> Option<PathBuf> {
    if !external {
        let f = if root.is_dir() { root.join(name) } else { root.to_path_buf() };
        return Some(f.canonicalize().unwrap_or(f));
    }
    if let Some((_, src)) = crate::load::PRELUDE.iter().find(|(n, _)| *n == name) {
        let home = std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from);
        let file = home.join(".nerva").join(name);
        std::fs::create_dir_all(file.parent()?).ok()?;
        if std::fs::read_to_string(&file).ok().as_deref() != Some(src) {
            std::fs::write(&file, src).ok()?;
        }
        return Some(file);
    }
    let (_, _, origins) = crate::load::read_inputs_with_origins(root);
    origins.into_iter().find(|(n, _)| n == name).map(|(_, p)| p.canonicalize().unwrap_or(p))
}
