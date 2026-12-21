//! Placement (RFC-038 D8, D9): `nerva check` moves a file that holds a layered keyword into the folder of that
//! keyword, fixes every importer's `import` path and the mirrored test path, and writes only if the whole project
//! still checks clean. The edits come from the reference table (`module:` keys), never from searching text.
use super::rename::{recheck, write_changes, Change};
use crate::load::Input;
use nerva_check::{layer_of, module_of, placement_target, Refs, Site};
use nerva_parser::{DeclKind, Item, Program};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct Move {
    pub from: String,
    pub to: String,
    pub symbols: Vec<String>,
}

pub(super) struct Edit {
    /// The file after the move.
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub before: String,
    pub after: String,
}

pub(super) struct Refusal {
    pub file: String,
    pub reason: String,
}

#[derive(Default)]
pub(super) struct Placement {
    pub dry_run: bool,
    pub moves: Vec<Move>,
    pub edits: Vec<Edit>,
    pub refused: Vec<Refusal>,
}

impl Placement {
    pub(super) fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.refused.is_empty()
    }

    pub(super) fn to_json(&self) -> Value {
        json!({
            "dry_run": self.dry_run,
            "moves": self.moves.iter().map(|m| json!({"from": m.from, "to": m.to, "symbols": m.symbols})).collect::<Vec<_>>(),
            "edits": self.edits.iter().map(|e| json!({"file": e.file, "line": e.line, "col": e.col, "before": e.before, "after": e.after, "kind": "import"})).collect::<Vec<_>>(),
            "refused": self.refused.iter().map(|r| json!({"file": r.file, "reason": r.reason})).collect::<Vec<_>>(),
        })
    }

    /// Where a file went, if it moved.
    pub(super) fn moved(&self, name: &str) -> Option<&str> {
        self.moves.iter().find(|m| m.from == name).map(|m| m.to.as_str())
    }
}

/// Which own files hold a declaration that belongs elsewhere, and where each goes. A refusal names the file and why.
pub(super) fn plan(inputs: &[Input], raw: &Program, folder_of: &dyn Fn(DeclKind) -> Option<&'static str>) -> (Vec<Move>, Vec<Refusal>) {
    let mut taken: BTreeSet<String> = inputs.iter().map(|i| i.0.clone()).collect();
    let (mut moves, mut refused) = (vec![], vec![]);
    for f in raw.files.iter().filter(|f| !f.external && !f.name.starts_with("std/") && nerva_check::old_folder(&f.name).is_none()) {
        let mut by_folder: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for item in &f.items {
            if let Item::Class(c) = item {
                if let Some(folder) = folder_of(c.kind) {
                    by_folder.entry(folder).or_default().push(c.name.clone());
                }
            }
        }
        let refuse = |reason: String| Refusal { file: f.name.clone(), reason };
        // RFC-049: a file in `usecase/` with types, records, contracts or plain classes and no usecase belongs in `domain/`
        if layer_of(&module_of(&f.name)) == Some("usecase") {
            let domain: Vec<String> = f
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Type(x) => Some(x.name.clone()),
                    Item::Record(x) => Some(x.name.clone()),
                    Item::Contract(x) => Some(x.name.clone()),
                    Item::Class(c) if c.kind == DeclKind::Class => Some(c.name.clone()),
                    _ => None,
                })
                .collect();
            if !domain.is_empty() {
                if by_folder.is_empty() {
                    by_folder.insert("domain", domain);
                } else {
                    refused.push(refuse("the file holds a usecase and domain declarations (types, records, contracts or plain classes): split the file".to_string()));
                    continue;
                }
            }
        }
        let mut folders = by_folder.keys();
        let (Some(&folder), second) = (folders.next(), folders.next()) else { continue };
        if layer_of(&module_of(&f.name)).is_none_or(|l| l != folder) {
            if let Some(other) = second {
                refused.push(refuse(format!("the file holds declarations for `{folder}/` and `{other}/`: split the file")));
                continue;
            }
            let Some(target) = placement_target(&f.name, folder) else {
                refused.push(refuse(format!("a declaration in `composition/` or `tests/` is not moved: move it to a file under `{folder}/`")));
                continue;
            };
            if taken.contains(&target) {
                refused.push(refuse(format!("`{target}` already exists")));
                continue;
            }
            let (test, test_target) = (nerva_check::test_path_of(&f.name), nerva_check::test_path_of(&target));
            let mirror = inputs.iter().any(|i| i.0 == test && !i.2);
            if mirror && taken.contains(&test_target) {
                refused.push(refuse(format!("`{test_target}` already exists")));
                continue;
            }
            taken.insert(target.clone());
            moves.push(Move { from: f.name.clone(), to: target, symbols: by_folder[folder].clone() });
            if mirror {
                taken.insert(test_target.clone());
                moves.push(Move { from: test, to: test_target, symbols: vec![] });
            }
        }
    }
    (moves, refused)
}

/// The moved and edited project: new inputs, the import edits, and the changes to write.
struct Built {
    inputs: Vec<Input>,
    edits: Vec<Edit>,
    changes: Vec<Change>,
}

/// Replaces `old` with `new` at each (line, col) in character columns, highest position first; `None` when the text
/// at a position is not `old`.
fn apply(text: &str, at: &[&Site], old: &str, new: &str) -> Option<String> {
    let mut lines: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect();
    let want: Vec<char> = old.chars().collect();
    let mut order: Vec<&&Site> = at.iter().collect();
    order.sort_by(|a, b| (b.line, b.col).cmp(&(a.line, a.col)));
    for s in order {
        let line = lines.get_mut(s.line as usize - 1)?;
        let (from, to) = (s.col as usize - 1, s.col as usize - 1 + s.len as usize);
        if line.get(from..to) != Some(&want[..]) {
            return None;
        }
        line.splice(from..to, new.chars());
    }
    Some(lines.into_iter().map(|l| l.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n"))
}

fn build(inputs: &[Input], refs: &Refs, moves: &[Move]) -> Result<Built, String> {
    let target_of = |name: &str| moves.iter().find(|m| m.from == name).map_or(name.to_string(), |m| m.to.clone());
    // one edit list per file: (site, old module, new module); a file can import several moved modules
    let mut per_file: BTreeMap<&str, Vec<(&Site, String, String)>> = BTreeMap::new();
    for m in moves {
        let (old, new) = (module_of(&m.from), module_of(&m.to));
        for s in refs.uses.get(&format!("module:{old}")).into_iter().flatten() {
            per_file.entry(s.file.as_str()).or_default().push((s, old.clone(), new.clone()));
        }
    }
    let (mut out, mut edits, mut changes) = (vec![], vec![], vec![]);
    for (name, text, ext) in inputs {
        let mut new_text = text.clone();
        if let Some(sites) = per_file.get(name.as_str()) {
            // apply one module at a time: a different new length only moves columns on the same line, and each
            // call edits highest position first, so group by module and re-read positions from the table
            let mut by_module: BTreeMap<(&str, &str), Vec<&Site>> = BTreeMap::new();
            sites.iter().for_each(|(s, o, n)| by_module.entry((o.as_str(), n.as_str())).or_default().push(s));
            let mut all: Vec<(&Site, &str, &str)> = by_module.iter().flat_map(|((o, n), v)| v.iter().map(move |s| (*s, *o, *n))).collect();
            all.sort_by(|a, b| (b.0.line, b.0.col).cmp(&(a.0.line, a.0.col)));
            for (s, o, n) in &all {
                new_text = apply(&new_text, &[s], o, n).ok_or_else(|| format!("the text at {name}:{}:{} is not `{o}`", s.line, s.col))?;
            }
            for (s, o, n) in &all {
                edits.push(Edit { file: target_of(name), line: s.line, col: s.col, before: o.to_string(), after: n.to_string() });
            }
        }
        let new_name = target_of(name);
        if !ext && new_text != *text {
            if let Ok(f) = nerva_fmt::format(&new_name, &new_text) {
                new_text = f;
            }
        }
        if *name != new_name {
            changes.push(Change { name: new_name.clone(), old: None, new: Some(new_text.clone()), perms_from: Some(name.clone()) });
            changes.push(Change { name: name.clone(), old: Some(text.clone()), new: None, perms_from: None });
        } else if new_text != *text {
            changes.push(Change { name: name.clone(), old: Some(text.clone()), new: Some(new_text.clone()), perms_from: None });
        }
        out.push((new_name, new_text, *ext));
    }
    edits.sort_by(|a, b| (&a.file, a.line, a.col).cmp(&(&b.file, b.line, b.col)));
    Ok(Built { inputs: out, edits, changes })
}

/// Plans the placement of every misplaced file and, unless `dry`, writes it. `blocked` is why nothing may move
/// (the project has other errors). Nothing is written unless the whole moved project checks clean.
pub(super) fn run(path: &Path, refs: &Refs, raw: &Program, sources: &[(String, String)], dry: bool, blocked: Option<&str>, folder_of: &dyn Fn(DeclKind) -> Option<&'static str>) -> Placement {
    let (inputs, _) = crate::load::read_inputs(path);
    let (moves, mut refused) = plan(&inputs, raw, folder_of);
    let mut p = Placement { dry_run: dry, moves: vec![], edits: vec![], refused: vec![] };
    let refuse_all = |moves: Vec<Move>, refused: &mut Vec<Refusal>, reason: &str| {
        refused.extend(moves.into_iter().filter(|m| !m.symbols.is_empty()).map(|m| Refusal { file: m.from, reason: reason.to_string() }));
    };
    if let Some(why) = blocked {
        refuse_all(moves, &mut refused, why);
    } else if sources.iter().any(|(n, t)| !inputs.iter().any(|i| i.0 == *n && i.1 == *t)) {
        refuse_all(moves, &mut refused, "a file changed on disk");
    } else if !moves.is_empty() {
        match build(&inputs, refs, &moves) {
            Err(why) => refuse_all(moves, &mut refused, &why),
            Ok(b) => {
                if let Some(e) = recheck(&b.inputs).first() {
                    refuse_all(moves, &mut refused, &format!("the move breaks {} at {}:{}", e.code, e.file, e.line));
                } else if let Err(d) = if dry { Ok(()) } else { write_changes(path, &b.changes, sources, "move") } {
                    let why = if d.code == "E1104" { "a file changed on disk".to_string() } else { d.message.clone() };
                    refuse_all(moves, &mut refused, &why);
                } else {
                    if !dry {
                        for m in &moves {
                            let mut dir = path.join(&m.from);
                            while dir.pop() && dir != path && std::fs::remove_dir(&dir).is_ok() {}
                        }
                    }
                    (p.moves, p.edits) = (moves, b.edits);
                }
            }
        }
    }
    p.refused = refused;
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::parse_inputs;

    const UC: &str = "usecase Greet \"Greets\" {\n\n  fn run() -> integer { 1 }\n\n}\n";
    const TWO: &str = "usecase Greet \"Greets\" {\n\n  fn run() -> integer { 1 }\n\n}\n\nclass Plain {\n\n  fn f() -> integer { 1 }\n\n}\n";

    type Files = Vec<(String, String)>;

    fn planned(files: &[(&str, &str)], f: &dyn Fn(DeclKind) -> Option<&'static str>) -> (Files, Files) {
        let inputs: Vec<Input> = files.iter().map(|(n, t)| (n.to_string(), t.to_string(), false)).collect();
        let (raw, diags, _) = parse_inputs(&inputs);
        assert!(diags.is_empty(), "{diags:?}");
        let (m, r) = plan(&inputs, &raw, f);
        (m.into_iter().map(|m| (m.from, m.to)).collect(), r.into_iter().map(|r| (r.file, r.reason)).collect())
    }

    fn uc(k: DeclKind) -> Option<&'static str> {
        nerva_check::folder_of(k)
    }

    #[test]
    fn targets_replace_a_layer_folder_and_prefix_anything_else() {
        for (from, to) in [("infra/greet.nrv", "usecase/greet.nrv"), ("host/a/b.nrv", "usecase/a/b.nrv"), ("loose.nrv", "usecase/loose.nrv"), ("misc/x.nrv", "usecase/misc/x.nrv")] {
            assert_eq!(planned(&[(from, UC)], &uc).0, [(from.to_string(), to.to_string())]);
        }
        assert!(planned(&[("usecase/ok.nrv", UC)], &uc).0.is_empty());
        assert!(planned(&[("misc/plain.nrv", "class Plain {\n\n  fn f() -> integer { 1 }\n\n}\n")], &uc).0.is_empty());
        // a file in a removed folder is E0614's, never moved
        assert!(planned(&[("application/a.nrv", UC)], &uc).0.is_empty());
    }

    #[test]
    fn composition_and_tests_files_and_existing_targets_are_refused() {
        let (m, r) = planned(&[("composition/main.nrv", UC)], &uc);
        assert!(m.is_empty() && r[0].1.contains("not moved"), "{r:?}");
        let (m, r) = planned(&[("misc/a.nrv", UC), ("usecase/misc/a.nrv", UC)], &uc);
        assert!(m.is_empty() && r[0].1.contains("`usecase/misc/a.nrv` already exists"), "{r:?}");
    }

    #[test]
    fn a_file_for_two_folders_is_refused_with_a_synthetic_table() {
        // a plain class lives anywhere, so the second folder is a test double: a plain class goes to `infra/`
        let table = |k: DeclKind| if k == DeclKind::Usecase { Some("usecase") } else { Some("infra") };
        let (m, r) = planned(&[("misc/both.nrv", TWO)], &table);
        assert!(m.is_empty() && r[0].1.contains("split the file"), "{r:?}");
    }

    #[test]
    fn a_mirrored_test_moves_with_its_file_and_both_names_are_taken() {
        let test = "import infra.a\n\ntest for Greet {\n  test \"t\" {\n    assert 1 == 1\n  }\n}\n";
        let (m, _) = planned(&[("infra/a.nrv", UC), ("tests/infra/a.nrvt", test)], &uc);
        assert_eq!(m, [("infra/a.nrv".to_string(), "usecase/a.nrv".to_string()), ("tests/infra/a.nrvt".to_string(), "tests/usecase/a.nrvt".to_string())]);
        let (m, r) = planned(&[("infra/a.nrv", UC), ("tests/infra/a.nrvt", test), ("tests/usecase/a.nrvt", test)], &uc);
        assert!(m.is_empty() && r[0].1.contains("tests/usecase/a.nrvt"), "{r:?}");
    }

    #[test]
    fn imports_are_edited_where_the_table_says_even_when_the_path_gets_longer() {
        let importer = "import misc.a\n\nclass Main {\n\n  fn main() -> integer { Greet.run() }\n\n}\n";
        let inputs: Vec<Input> = [("misc/a.nrv", UC), ("main.nrv", importer)].iter().map(|(n, t)| (n.to_string(), t.to_string(), false)).collect();
        let (raw, _, _) = parse_inputs(&inputs);
        let (_, refs) = nerva_check::check_refs(&nerva_parser::lower(&raw));
        let moves = vec![Move { from: "misc/a.nrv".into(), to: "usecase/long/a.nrv".into(), symbols: vec![] }];
        let b = build(&inputs, &refs, &moves).unwrap();
        assert!(b.inputs.iter().any(|i| i.0 == "usecase/long/a.nrv") && b.inputs.iter().any(|i| i.1.starts_with("import usecase.long.a\n")));
        assert_eq!((b.edits.len(), b.edits[0].before.as_str(), b.edits[0].after.as_str()), (1, "misc.a", "usecase.long.a"));
        assert!(recheck(&b.inputs).is_empty());
    }
}
