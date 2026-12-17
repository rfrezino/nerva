//! Project hygiene warnings that need the whole program and the reference table (W0713-W0715): a served
//! project with no layer folders, function bodies written twice, functions nobody calls.
use crate::layers::{COMPOSITION, LAYERS, TESTS};
use crate::Refs;
use nerva_diagnostics::Diagnostic;
use nerva_parser::*;
use std::collections::{HashMap, HashSet};

/// First `http_serve` call of a file, if any.
struct Serves(Option<Pos>);
impl Visit for Serves {
    fn expr(&mut self, e: &Expr) {
        if let ExprKind::Call { callee, .. } = &e.kind {
            if callee == "http_serve" && self.0.is_none() {
                self.0 = Some(e.pos);
            }
        }
    }
}

/// The body as a string without positions, so two bodies compare by what they say.
fn shape(f: &FnDecl) -> String {
    let s = format!("{:?}{:?}", f.params.iter().map(|p| (&p.name, &p.ty.name)).collect::<Vec<_>>(), f.body);
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(i) = rest.find("Pos {") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find('}').map_or("", |j| &rest[i + j + 1..]);
    }
    out + rest
}

/// `own_package`: the project is a package, whose public functions are for others to call (W0715 skips them).
pub fn hygiene(p: &Program, refs: &Refs, own_package: bool) -> Vec<Diagnostic> {
    let mut out = vec![];
    let own = || p.files.iter().filter(|f| !f.external);

    // W0713: serving HTTP with every file at the top level
    let layered = own().any(|f| f.name.split_once('/').is_some_and(|(d, _)| LAYERS.contains(&d) || d == COMPOSITION));
    if !layered {
        for f in own() {
            let mut v = Serves(None);
            for it in &f.items {
                match it {
                    Item::Class(c) => c.members.iter().for_each(|m| if let Member::Fn(d) = m { walk_fn(&mut v, d) }),
                    Item::Fn(d) => walk_fn(&mut v, d),
                    _ => {}
                }
            }
            if let Some(at) = v.0 {
                out.push(Diagnostic::warning("W0713", &f.name, at.line, at.col, "the project serves HTTP but has no layer folders: every file is at the top level").fix("put files in `domain/` (types, records, contracts), `usecase/` (what the service does), `infra/` (storage, clocks, files), `host/` (the HTTP edge) and `composition/` (wiring)"));
                break;
            }
        }
    }

    // W0714: the same function body twice
    let mut seen: HashMap<String, String> = HashMap::new();
    for f in own().filter(|f| !f.name.starts_with("tests/")) {
        for it in &f.items {
            let Item::Class(c) = it else { continue };
            for m in &c.members {
                let Member::Fn(d) = m else { continue };
                let size = d.body.stmts.len() + usize::from(d.body.tail.is_some());
                if d.foreign.is_some() || d.is_override || size < 3 {
                    continue;
                }
                let sym = format!("{}.{}", c.name, d.name);
                let key = shape(d);
                if let Some(first) = seen.get(&key) {
                    out.push(Diagnostic::warning("W0714", &f.name, d.pos.line, d.pos.col, format!("`{sym}` has the same body as `{first}`")).symbol(&sym).fix("keep one function and call it from both places"));
                } else {
                    seen.insert(key, sym);
                }
            }
        }
    }

    // W0715: a function nobody calls, or only tests call
    if refs.unresolved_handlers.is_empty() {
        let mut entries: HashSet<String> = HashSet::new();
        for f in &p.files {
            for it in &f.items {
                if let Item::Application(a) = it {
                    entries.extend(a.start_fn());
                }
            }
        }
        // a library or a snippet has no entry: its functions are for others to call
        let has_main = refs.decls.iter().any(|(k, d)| k.starts_with("fn:") && d.kind == "function" && d.bare == "main" && !d.external);
        if entries.is_empty() && !has_main {
            return out;
        }
        let family: HashSet<&str> = refs.overrides.iter().flat_map(|(k, v)| [k.as_str(), v.as_str()]).collect();
        let implemented: HashSet<&str> = refs.impl_ops.keys().map(String::as_str).collect();
        for (key, d) in &refs.decls {
            let Some(name) = key.strip_prefix("fn:") else { continue };
            if d.kind != "function" || d.external || d.foreign || d.bare == "main" || family.contains(key.as_str()) || implemented.contains(name) || entries.contains(name) {
                continue;
            }
            let Some(site) = d.sites.first() else { continue };
            if site.file.starts_with("tests/") || (own_package && site.file.split('/').next() != Some(TESTS)) {
                continue;
            }
            let uses: Vec<_> = refs.uses.get(key).map(|u| u.iter().filter(|s| s.in_fn != name).collect()).unwrap_or_default();
            let (code_use, test_use) = (uses.iter().any(|s| !s.in_fn.starts_with("test ")), !uses.is_empty());
            if code_use {
                continue;
            }
            let msg = if test_use { format!("`{name}` is only called from tests") } else { format!("`{name}` is never called") };
            out.push(Diagnostic::warning("W0715", &site.file, site.line, site.col, msg).symbol(name).fix("delete it, or call it from the code that needs it; a function only its tests use is dead weight"));
        }
    }
    out
}
