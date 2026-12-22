//! `nerva rename <path> <symbol> <new>` (RFC-029): edits exactly the positions the checker recorded for the
//! symbol, re-checks the whole project in memory, and writes only if it still passes. It never searches text.
use super::Ctx;
use crate::load::{parse_inputs, read_inputs, Input};
use crate::output::emit;
use nerva_check::{Decl, Site};
use nerva_diagnostics::Diagnostic;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file of a refusal that points at no place in the project.
pub(super) const NOWHERE: &str = "<rename>";

const TYPE_KINDS: [&str; 7] = ["class", "impl", "contract", "record", "type", "variant", "app"];

/// An error diagnostic with the source line quoted, so an agent need not open the file.
pub(super) fn diag(code: &str, at: Option<&Site>, fallback: &str, msg: String, fix: &str, sources: &[(String, String)]) -> Diagnostic {
    let (file, line, col) = at.map_or((fallback, 1, 1), |s| (s.file.as_str(), s.line, s.col));
    let mut d = Diagnostic::error(code, file, line, col, msg).fix(fix);
    d.source = sources.iter().find(|(n, _)| n == file).and_then(|(_, t)| t.lines().nth(line.saturating_sub(1) as usize)).map(|t| t.trim_end().to_string());
    d
}

fn disk(path: &Path, name: &str) -> PathBuf {
    if path.is_dir() { path.join(name) } else { path.to_path_buf() }
}

/// Why `new` cannot be a name here, if it cannot.
fn invalid(new: &str, old: &str, kind: &str) -> Option<&'static str> {
    let mut cs = new.chars();
    let first = cs.next();
    if new.is_empty() {
        Some("it is empty")
    } else if new.contains('.') {
        Some("it contains a dot")
    } else if !first.is_some_and(|c| c.is_alphabetic() || c == '_') || !new.chars().all(|c| c.is_alphanumeric() || c == '_') {
        Some("it is not a name")
    } else if nerva_parser::KEYWORDS.contains(&new) || new == "_" {
        Some("it is a keyword")
    } else if new == old {
        Some("it is the current name")
    } else if matches!(kind, "parameter" | "local") && (first.is_some_and(char::is_uppercase) || new == "None") {
        Some("a variable starts with a lowercase letter")
    } else if matches!(kind, "contract" | "implementation") && nerva_check::CAPS.contains(&new) {
        Some("it is a built-in capability")
    } else {
        None
    }
}

/// The key of a declaration that `new` would clash with, if there is one.
fn clash(refs: &nerva_check::Refs, key: &str, d: &Decl, new: &str) -> Option<String> {
    let owner = key.split_once(':').map_or(key, |x| x.1);
    let candidates: Vec<String> = match d.kind {
        "function" => match owner.rsplit_once('.') {
            Some((class, _)) => vec![format!("fn:{class}.{new}")],
            None => TYPE_KINDS.iter().chain(&["fn"]).map(|k| format!("{k}:{new}")).collect(),
        },
        "operation" => vec![format!("op:{}.{new}", owner.rsplit_once('.').map_or("", |x| x.0))],
        "field" => vec![format!("field:{}.{new}", owner.rsplit_once('.').map_or("", |x| x.0))],
        "parameter" | "local" => vec![format!("local:{}#{new}", owner.rsplit_once('#').map_or("", |x| x.0))],
        _ => TYPE_KINDS.iter().chain(&["fn"]).map(|k| format!("{k}:{new}")).collect(),
    };
    candidates.into_iter().find(|k| refs.decls.contains_key(k))
}

/// Replaces `old` with `new` at each site (character columns), highest position first so earlier ones stay valid.
fn apply(text: &str, sites: &[&Site], old: &str, new: &str) -> Result<String, Site> {
    let mut lines: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect();
    let mut order: Vec<&&Site> = sites.iter().collect();
    order.sort_by(|a, b| (b.line, b.col).cmp(&(a.line, a.col)));
    let want: Vec<char> = old.chars().collect();
    for s in order {
        let line = lines.get_mut(s.line as usize - 1).ok_or_else(|| (**s).clone())?;
        let (from, to) = (s.col as usize - 1, s.col as usize - 1 + s.len as usize);
        if line.get(from..to) != Some(&want[..]) {
            return Err((**s).clone());
        }
        line.splice(from..to, new.chars());
    }
    Ok(lines.into_iter().map(|l| l.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n"))
}

/// Parse, lower, check and structure-check a whole project held in memory; the errors, if any.
pub(super) fn recheck(inputs: &[Input]) -> Vec<Diagnostic> {
    let (raw, mut diags, _) = parse_inputs(inputs);
    if diags.is_empty() {
        diags = nerva_check::check(&nerva_parser::lower(&raw));
        diags.extend(nerva_check::structure(&raw));
    }
    diags.retain(Diagnostic::is_error);
    diags
}

/// One file of an all-or-nothing write: `old` None creates it, `new` None deletes it. A created file takes the
/// permissions of `perms_from` (the file it was moved from), an edited one keeps its own.
pub(super) struct Change {
    pub name: String,
    pub old: Option<String>,
    pub new: Option<String>,
    pub perms_from: Option<String>,
}

fn write_failure(verb: &str, name: &str, e: std::io::Error, restored: usize, sources: &[(String, String)]) -> Box<Diagnostic> {
    Box::new(diag("E0005", None, name, format!("cannot write `{name}`: {e}; {restored} file(s) already restored (cannot {verb})"), &format!("check the permissions of `{name}` and retry"), sources).tap(|d| d.file = name.to_string()))
}

/// Applies every change or none: checks the disk still holds each `old` (and nothing sits at a created path), writes
/// temp files beside the targets, renames them into place, then deletes; any failure restores what was done.
pub(super) fn write_changes(path: &Path, changes: &[Change], sources: &[(String, String)], verb: &str) -> Result<(), Box<Diagnostic>> {
    for c in changes {
        let on_disk = std::fs::read_to_string(disk(path, &c.name)).ok();
        let stale = match &c.old {
            Some(old) => on_disk.as_deref() != Some(old.as_str()),
            None => disk(path, &c.name).exists(),
        };
        if stale {
            let d = diag("E1104", None, &c.name, format!("cannot {verb}: `{}` changed after analysis; nothing was written", c.name), &format!("re-run `nerva {}` with the same arguments", if verb == "move" { "check" } else { verb }), sources);
            return Err(Box::new(d.tap(|d| d.file = c.name.clone())));
        }
    }
    let tmp = |name: &str| PathBuf::from(format!("{}.tmp-{}", disk(path, name).display(), std::process::id()));
    // folders this write creates, outermost first, so a restore can remove them again
    let mut made: Vec<PathBuf> = vec![];
    for c in changes.iter().filter(|c| c.new.is_some() && c.old.is_none()) {
        let mut missing: Vec<PathBuf> = disk(path, &c.name).ancestors().skip(1).take_while(|a| !a.exists()).map(Path::to_path_buf).collect();
        missing.reverse();
        for dir in missing {
            if let Err(e) = std::fs::create_dir(&dir) {
                undo_dirs(&made);
                return Err(write_failure(verb, &c.name, e, 0, sources));
            }
            made.push(dir);
        }
    }
    let writes: Vec<&Change> = changes.iter().filter(|c| c.new.is_some()).collect();
    for (i, c) in writes.iter().enumerate() {
        let from = c.perms_from.as_deref().unwrap_or(&c.name);
        let res = std::fs::write(tmp(&c.name), c.new.as_deref().unwrap_or("")).and_then(|_| std::fs::set_permissions(tmp(&c.name), std::fs::metadata(disk(path, from))?.permissions()));
        if let Err(e) = res {
            writes[..=i].iter().for_each(|c| drop(std::fs::remove_file(tmp(&c.name))));
            undo_dirs(&made);
            return Err(write_failure(verb, &c.name, e, 0, sources));
        }
    }
    let restore = |placed: usize, deleted: usize, made: &[PathBuf]| {
        writes[placed..].iter().for_each(|c| drop(std::fs::remove_file(tmp(&c.name))));
        for c in &writes[..placed] {
            match &c.old {
                Some(old) => drop(std::fs::write(disk(path, &c.name), old)),
                None => drop(std::fs::remove_file(disk(path, &c.name))),
            }
        }
        for c in changes.iter().filter(|c| c.new.is_none()).take(deleted) {
            drop(std::fs::write(disk(path, &c.name), c.old.as_deref().unwrap_or("")));
        }
        undo_dirs(made);
    };
    for (i, c) in writes.iter().enumerate() {
        if let Err(e) = std::fs::rename(tmp(&c.name), disk(path, &c.name)) {
            restore(i, 0, &made);
            return Err(write_failure(verb, &c.name, e, i, sources));
        }
    }
    for (i, c) in changes.iter().filter(|c| c.new.is_none()).enumerate() {
        if let Err(e) = std::fs::remove_file(disk(path, &c.name)) {
            restore(writes.len(), i, &made);
            return Err(write_failure(verb, &c.name, e, writes.len() + i, sources));
        }
    }
    Ok(())
}

/// Removes the folders a write created, innermost first, if they are still empty.
fn undo_dirs(made: &[PathBuf]) {
    made.iter().rev().for_each(|d| drop(std::fs::remove_dir(d)));
}

/// Writes every file or none (rename): each file is edited in place.
fn write_all(path: &Path, files: &[(String, String, String)], sources: &[(String, String)]) -> Result<(), Box<Diagnostic>> {
    let changes: Vec<Change> = files.iter().map(|(n, old, new)| Change { name: n.clone(), old: Some(old.clone()), new: Some(new.clone()), perms_from: None }).collect();
    write_changes(path, &changes, sources, "rename")
}

trait Tap: Sized {
    fn tap(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}
impl<T> Tap for T {}

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, diags, sources, failed, refs, .. } = c;
    let flag = |p: &str| args.iter().find_map(|a| a.strip_prefix(p).map(String::from));
    let positional: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--")).collect();
    let (sym, new) = match (flag("--symbol="), flag("--to="), positional.len()) {
        (Some(s), Some(n), _) => (s, n),
        (None, None, 3) => (positional[1].clone(), positional[2].clone()),
        _ => {
            eprintln!("rename needs <path> <symbol> <new-name>\n{}", crate::load::USAGE);
            return 2;
        }
    };
    let dry = args.iter().any(|a| a == "--dry-run");
    let refuse = |d: Diagnostic| {
        emit(json, vec![d], None);
        1
    };
    if failed {
        let errors: Vec<&Diagnostic> = diags.iter().filter(|d| d.is_error()).collect();
        let first = errors[0];
        let msg = format!("cannot rename `{sym}`: the project has {} error(s) before the change; nothing was written", errors.len());
        let mut d = Diagnostic::error("E1104", &first.file, first.line, first.col, msg).fix(format!("fix the errors above, run `nerva check {path}`, then retry"));
        d.source = first.source.clone();
        let mut all = diags.clone();
        all.push(d);
        emit(json, all, None);
        return 1;
    }
    let keys = refs.resolve(&sym);
    let site_of = |k: &str| refs.decls[k].sites.first().cloned();
    let Some(key) = keys.first().filter(|_| keys.len() == 1) else {
        if keys.is_empty() {
            let close = refs.close_matches(&sym);
            let fix = match close.first() {
                Some(m) => format!("run `nerva explain {path} {m} --refs`, or qualify as `Class.fn`"),
                None => "qualify it as `Class.fn`, `Contract.op`, `Record.field` or `Class.fn#local`".to_string(),
            };
            return refuse(diag("E1101", None, NOWHERE, format!("cannot rename `{sym}`: no class, record, contract, function or field with that name; nothing was written"), &fix, &sources));
        }
        let mut d = diag("E1101", site_of(&keys[0]).as_ref(), NOWHERE, format!("cannot rename `{sym}`: it names {} declarations; nothing was written", keys.len()), &format!("qualify it, for example `Class.{sym}`"), &sources);
        for k in &keys[1..] {
            if let Some(s) = site_of(k) {
                d = d.also(&s.file, s.line, s.col, format!("`{k}` is declared here"));
            }
        }
        return refuse(d);
    };
    let decl = &refs.decls[key];
    let at = site_of(key);
    if let Some(root) = refs.overrides.get(key) {
        let r = root.trim_start_matches("fn:");
        return refuse(diag("E1105", at.as_ref(), NOWHERE, format!("cannot rename `{sym}`: it overrides `{r}`, and an override family is renamed from its root; nothing was written"), &format!("run `nerva rename {path} {r} {new}`"), &sources));
    }
    if decl.external || decl.foreign {
        let first = at.as_ref().map_or("", |s| s.file.as_str());
        let whose = if decl.foreign { "foreign code" } else if first.starts_with("std/") { "the prelude" } else { "a package" };
        let fix = "rename only symbols in your own files; to rename the Nerva wrapper, rename the fn that calls it";
        return refuse(diag("E1103", at.as_ref(), NOWHERE, format!("cannot rename `{sym}`: it is defined in {whose}; nothing was written"), fix, &sources));
    }
    if matches!(decl.kind, "parameter" | "local") && decl.sites.len() > 1 {
        let mut d = diag("E1101", at.as_ref(), NOWHERE, format!("cannot rename `{sym}`: the name is bound {} times in the function; nothing was written", decl.sites.len()), "give the bindings distinct names by hand, then rename one", &sources);
        for s in &decl.sites[1..] {
            d = d.also(&s.file, s.line, s.col, "bound here too");
        }
        return refuse(d);
    }
    if let Some(why) = invalid(&new, &decl.bare, decl.kind) {
        let fix = "choose a name that starts with a letter, has no dot and is not a keyword";
        return refuse(diag("E1102", at.as_ref(), NOWHERE, format!("cannot rename `{sym}` to `{new}`: `{new}` is not a valid name ({why}); nothing was written"), fix, &sources));
    }
    if let Some(other) = clash(&refs, key, decl, &new) {
        let there = site_of(&other);
        let mut d = diag("E1102", there.as_ref(), NOWHERE, format!("cannot rename `{sym}` to `{new}`: `{new}` is already declared here; nothing was written"), &format!("choose another name, or rename `{new}` first"), &sources);
        if let Some(s) = &at {
            d = d.also(&s.file, s.line, s.col, format!("`{sym}` is declared here"));
        }
        return refuse(d);
    }
    if matches!(decl.kind, "function" | "class") && !refs.unresolved_handlers.is_empty() {
        let h = &refs.unresolved_handlers[0];
        let d = diag("E1104", Some(h), NOWHERE, format!("cannot rename `{sym}`: `http_serve` names functions at a place that cannot be edited safely; nothing was written"), "pass the handler as a function reference `Class.fn`, then retry", &sources);
        return refuse(d);
    }

    // a function the solution's slot lists (`ops`) is part of what the solution calls: renaming it would break the slot
    if decl.kind == "function" {
        let (slots, _) = crate::project::slots(Path::new(path));
        let required = slots.iter().any(|s| match s {
            nerva_check::Slot::Usecase { class, ops, .. } | nerva_check::Slot::Class { class, ops, .. } => sym.strip_prefix(&format!("{class}.")).is_some_and(|f| ops.iter().any(|o| o.split('(').next() == Some(f))),
            nerva_check::Slot::Contract { .. } => false,
        });
        if required {
            return refuse(diag("E1104", at.as_ref(), NOWHERE, format!("cannot rename `{sym}`: a solution slot requires this function (a slot of an adopted solution); nothing was written"), "keep the name the solution expects, or change the slot in the solution first", &sources));
        }
    }

    // one edit per recorded site; the table, not the text, says where
    // a `self` site is a reference for `explain`, but its text is `self`, not the name
    let sites: Vec<_> = refs.family_sites(key).into_iter().filter(|s| s.kind != "self").collect();
    let mut by_file: BTreeMap<&str, Vec<&Site>> = BTreeMap::new();
    sites.iter().for_each(|s| by_file.entry(s.file.as_str()).or_default().push(s));
    let (mut inputs, _) = read_inputs(Path::new(path));
    let mut edited: Vec<(String, String, String)> = vec![]; // name, before, after
    for (name, fsites) in &by_file {
        let Some(before) = sources.iter().find(|(n, _)| n == name).map(|(_, t)| t.clone()) else {
            return refuse(diag("E1104", fsites.first().copied(), NOWHERE, format!("cannot rename `{sym}`: `{name}` is not one of the project's own files; nothing was written"), "rename by hand", &sources));
        };
        if !inputs.iter().any(|i| i.0 == *name && i.1 == before) {
            return refuse(diag("E1104", None, name, format!("cannot rename `{sym}`: `{name}` changed after analysis; nothing was written"), &format!("re-run `nerva rename {path} {sym} {new}`"), &sources).tap(|d| d.file = name.to_string()));
        }
        match apply(&before, fsites, &decl.bare, &new) {
            Ok(after) => edited.push((name.to_string(), before, after)),
            Err(bad) => {
                let msg = format!("cannot rename `{sym}`: the text at this position is not `{}`; nothing was written", decl.bare);
                return refuse(diag("E1104", Some(&bad), path, msg, "rename by hand", &sources));
            }
        }
    }
    let put = |inputs: &mut Vec<Input>, edited: &[(String, String, String)]| {
        for (name, _, after) in edited {
            if let Some(i) = inputs.iter_mut().find(|i| i.0 == *name) {
                i.1 = after.clone();
            }
        }
    };
    let undone = |errs: &[Diagnostic]| {
        let e = &errs[0];
        let msg = format!("rename of `{sym}` to `{new}` was undone: the project fails check afterwards ({} at {}:{}:{}); nothing was written", e.code, e.file, e.line, e.col);
        let mut d = diag("E1104", None, &e.file, msg, "report the first error above, or rename by hand", &sources);
        (d.line, d.col, d.source) = (e.line, e.col, e.source.clone().or(d.source));
        sites.iter().take(20).for_each(|s| d = d.clone().also(&s.file, s.line, s.col, "edited site"));
        d
    };
    put(&mut inputs, &edited);
    let errs = recheck(&inputs);
    if !errs.is_empty() {
        return refuse(undone(&errs));
    }
    // canonical formatting for the edited files only (a longer name can change how a block fits)
    let mut reformatted = vec![];
    for (name, _, after) in edited.iter_mut() {
        if let Ok(f) = nerva_fmt::format(name, after) {
            if f != *after {
                *after = f;
                reformatted.push(name.clone());
            }
        }
    }
    put(&mut inputs, &edited);
    let errs = recheck(&inputs);
    if !errs.is_empty() {
        return refuse(undone(&errs));
    }
    // a solution project's `[solution] slots` name contracts, usecases and classes: keep them in step
    if let Ok(before) = std::fs::read_to_string(Path::new(path).join("nerva.toml")) {
        let after = ["contract", "usecase", "class"].iter().fold(before.clone(), |t, k| t.replace(&format!("{k} = \"{}\"", decl.bare), &format!("{k} = \"{new}\"")));
        if after != before {
            edited.push(("nerva.toml".into(), before, after));
        }
    }
    let comments: usize = sources.iter().map(|(n, t)| nerva_lexer::lex_with_comments(n, t).2.iter().filter(|c| c.text.contains(&decl.bare)).count()).sum();
    if !dry {
        if let Err(d) = write_all(Path::new(path), &edited, &sources) {
            return refuse(*d);
        }
    }
    let files: Vec<_> = by_file
        .iter()
        .map(|(name, fs)| {
            let sites: Vec<_> = fs.iter().map(|s| json!({"line": s.line, "col": s.col, "len": s.len, "before": decl.bare, "after": new, "kind": s.kind})).collect();
            json!({"file": name, "edits": fs.len(), "sites": sites})
        })
        .collect();
    let run = "nerva check <path>";
    let result = json!({
        "symbol": sym, "to": new, "kind": decl.kind, "dry_run": dry, "applied": !dry, "edits": sites.len(), "files": files,
        "reformatted": reformatted, "not_edited": {"comments_mentioning": comments}, "run": run,
    });
    if json {
        emit(true, vec![], Some(result));
    } else {
        for s in &sites {
            println!("{}:{}:{}: {} -> {new} ({})", s.file, s.line, s.col, decl.bare, s.kind);
        }
        if comments > 0 {
            println!("not edited: {comments} comment(s) mention `{}`", decl.bare);
        }
        println!("{}run: {run}", if dry { "dry run, nothing written\n" } else { "" });
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(line: u32, col: u32, len: u32) -> Site {
        Site { file: "f.nrv".into(), line, col, len, kind: "call", in_fn: String::new() }
    }

    #[test]
    fn names_are_validated_before_anything_is_looked_up() {
        assert_eq!(invalid("let", "x", "function"), Some("it is a keyword"));
        assert_eq!(invalid("a.b", "x", "function"), Some("it contains a dot"));
        assert_eq!(invalid("2x", "x", "function"), Some("it is not a name"));
        assert_eq!(invalid("x", "x", "function"), Some("it is the current name"));
        assert_eq!(invalid("Upper", "x", "local"), Some("a variable starts with a lowercase letter"));
        assert_eq!(invalid("Clock", "Store", "contract"), Some("it is a built-in capability"));
        assert_eq!(invalid("Clock", "Shop", "application"), None);
        assert_eq!(invalid("naïve_ok", "x", "function"), None);
    }

    #[test]
    fn edits_use_character_columns_and_refuse_text_that_is_not_the_old_name() {
        // `é` is two bytes: a byte offset would cut it
        let text = "let s = \"é\" + Foo.bar() + Foo.bar()\n";
        let (a, b) = (site(1, 15, 3), site(1, 27, 3));
        assert_eq!(apply(text, &[&a, &b], "Foo", "Quux").unwrap(), "let s = \"é\" + Quux.bar() + Quux.bar()\n");
        assert_eq!(apply(text, &[&site(1, 16, 3)], "Foo", "Quux").unwrap_err().col, 16);
        assert!(apply(text, &[&site(9, 1, 3)], "Foo", "Quux").is_err());
    }

    #[test]
    fn a_file_that_changed_on_disk_after_analysis_stops_the_write() {
        let dir = scratch("unit");
        std::fs::write(dir.join("a.nrv"), "changed").unwrap();
        let files = vec![("a.nrv".to_string(), "analysed".to_string(), "renamed".to_string())];
        let d = write_all(&dir, &files, &[]).unwrap_err();
        assert!(d.code == "E1104" && d.message.contains("changed after analysis") && d.file == "a.nrv");
        assert_eq!(std::fs::read_to_string(dir.join("a.nrv")).unwrap(), "changed");
    }

    /// A scratch folder that removes itself when the test ends, even on a failed assert.
    struct Scratch(PathBuf);

    impl std::ops::Deref for Scratch {
        type Target = PathBuf;
        fn deref(&self) -> &PathBuf {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("nerva-writechanges-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn mv(from: &str, to: &str, text: &str) -> Vec<Change> {
        vec![
            Change { name: to.into(), old: None, new: Some(text.into()), perms_from: Some(from.into()) },
            Change { name: from.into(), old: Some("old".into()), new: None, perms_from: None },
        ]
    }

    #[test]
    fn a_move_creates_the_target_and_its_folder_and_deletes_the_source() {
        let dir = scratch("move");
        std::fs::create_dir_all(dir.join("infra")).unwrap();
        std::fs::write(dir.join("infra/a.nrv"), "old").unwrap();
        write_changes(&dir, &mv("infra/a.nrv", "usecase/a.nrv", "new"), &[], "move").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("usecase/a.nrv")).unwrap(), "new");
        assert!(!dir.join("infra/a.nrv").exists());
    }

    #[test]
    fn a_failed_write_leaves_no_folder_it_made_and_no_file_changed() {
        let dir = scratch("restore");
        std::fs::write(dir.join("a.nrv"), "old").unwrap();
        std::fs::write(dir.join("blocked"), "a file, not a folder").unwrap();
        let create = |name: &str| Change { name: name.into(), old: None, new: Some("n".into()), perms_from: Some("a.nrv".into()) };
        let changes = vec![create("made/a.nrv"), create("blocked/sub/b.nrv"), Change { name: "a.nrv".into(), old: Some("old".into()), new: Some("edited".into()), perms_from: None }];
        assert!(write_changes(&dir, &changes, &[], "move").is_err());
        assert!(!dir.join("made").exists());
        assert_eq!(std::fs::read_to_string(dir.join("a.nrv")).unwrap(), "old");
    }

    #[test]
    fn a_created_path_that_appeared_after_analysis_stops_the_write() {
        let dir = scratch("exists");
        std::fs::create_dir_all(dir.join("infra")).unwrap();
        std::fs::create_dir_all(dir.join("usecase")).unwrap();
        std::fs::write(dir.join("infra/a.nrv"), "old").unwrap();
        std::fs::write(dir.join("usecase/a.nrv"), "mine").unwrap();
        let d = write_changes(&dir, &mv("infra/a.nrv", "usecase/a.nrv", "new"), &[], "move").unwrap_err();
        assert_eq!(d.code, "E1104");
        assert_eq!(std::fs::read_to_string(dir.join("usecase/a.nrv")).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(dir.join("infra/a.nrv")).unwrap(), "old");
    }
}
