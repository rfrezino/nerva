use crate::layers::*;
use nerva_diagnostics::Diagnostic;
use nerva_parser::*;
use std::collections::HashMap;

/// Class rules on the program as written (before `lower`): every function lives in a class (E0701),
/// class names are unique (E0103), and one class per file is advised (W0707).
/// RFC-003: foreign declarations live only in contract-satisfying classes, declare what they reach,
/// and use types that cross the C boundary by value (`integer` = C long, `bool`, `text` copied in and out).
fn foreign_rules(c: &nerva_parser::ClassDecl, d: &FnDecl, file: &str, out: &mut Vec<Diagnostic>) {
    if d.foreign.is_none() {
        return;
    }
    let sym = format!("{}.{}", c.name, d.name);
    if c.satisfies.is_empty() {
        out.push(Diagnostic::error("E1001", file, d.pos.line, d.pos.col, format!("`unsafe extern` in `{}`, which does not satisfy a contract", c.name)).symbol(&sym).fix("make the class satisfy a contract, so callers depend on the contract and not on foreign code"));
    }
    if d.needs.is_empty() {
        out.push(Diagnostic::error("E1002", file, d.pos.line, d.pos.col, format!("foreign fn `{sym}` declares no capability")).symbol(&sym).fix("add `needs <Capability>`: foreign code is opaque to effect tracking"));
    }
    let bad = |t: &nerva_parser::TypeRef, ret: bool| !t.args.is_empty() || !(["integer", "bool", "text"].contains(&t.name.as_str()) || (ret && t.name == "unit"));
    let tys = d.params.iter().map(|p| (&p.ty, false, p.pos)).chain(d.ret.iter().map(|t| (t, true, d.pos)));
    for (t, ret, pos) in tys {
        if bad(t, ret) {
            out.push(Diagnostic::error("E1003", file, pos.line, pos.col, format!("type `{}` cannot cross the C boundary in `{sym}`", t.name)).symbol(&sym).fix("use integer, bool or text"));
        }
    }
}

pub fn structure(p: &Program) -> Vec<Diagnostic> {
    let mut out = vec![];
    let mut seen: HashMap<&str, ()> = HashMap::new();
    let targets: std::collections::HashSet<&str> = p
        .files
        .iter()
        .flat_map(|f| &f.items)
        .filter_map(|i| match i {
            Item::Class(c) => Some(c.name.as_str()),
            Item::Application(a) => Some(a.name.as_str()),
            _ => None,
        })
        .collect();
    let defined_in: HashMap<&str, &str> = p
        .files
        .iter()
        .flat_map(|f| f.items.iter().filter_map(move |i| match i {
            Item::Class(c) => Some((c.name.as_str(), f.name.as_str())),
            Item::Application(a) => Some((a.name.as_str(), f.name.as_str())),
            _ => None,
        }))
        .collect();
    for f in &p.files {
        let mut classes = 0;
        let blocks = f.items.iter().filter(|i| matches!(i, Item::TestFor(_))).count();
        let others = f.items.iter().any(|i| !matches!(i, Item::TestFor(_) | Item::Import(_)));
        if let Some(new) = old_folder(&f.name).filter(|_| !f.external) {
            let (old, rest) = f.name.split_once('/').unwrap_or_default();
            let to = format!("{new}/{rest}");
            out.push(
                Diagnostic::error("E0614", &f.name, 1, 1, format!("`{old}/` is not a layer folder: files live in `domain/`, `usecase/`, `infra/`, `host/` or `composition/`"))
                    .fix(format!("move the file to `{to}` and import it as `import {}`", module_of(&to))),
            );
        }
        if f.name.starts_with("tests/") && f.name.ends_with(".nrv") && !f.external {
            out.push(
                Diagnostic::error("E0713", &f.name, 1, 1, "test files under `tests/` use the `.nrvt` suffix")
                    .fix(format!("rename it to `{}t`", f.name)),
            );
        }
        // RFC-049: `usecase/` holds usecases only; types, records, contracts and plain classes belong in `domain/`
        if !f.external && layer_of(&module_of(&f.name)) == Some("usecase") {
            for item in &f.items {
                let (kind, name, pos) = match item {
                    Item::Type(x) => (if x.alias().is_some() { "type" } else { "enum" }, x.name.as_str(), x.pos),
                    Item::Record(x) => ("record", x.name.as_str(), x.pos),
                    Item::Contract(x) => ("contract", x.name.as_str(), x.pos),
                    Item::Class(x) if x.kind == DeclKind::Class => ("class", x.name.as_str(), x.pos),
                    _ => continue,
                };
                let fix = match placement_target(&f.name, "domain") {
                    Some(t) if !f.items.iter().any(|i| matches!(i, Item::Class(c) if c.kind != DeclKind::Class)) => format!("run `nerva check` to move the file to `{t}`"),
                    _ => "move it to a file under `domain/` (a file that also holds a usecase must be split)".to_string(),
                };
                out.push(Diagnostic::error("E0520", &f.name, pos.line, pos.col, format!("{kind} `{name}` is in `usecase/`, which holds usecases only: it belongs in `domain/`")).symbol(name).fix(fix));
            }
        }
        let declared: std::collections::HashSet<&str> = f.items.iter().filter_map(|i| if let Item::Contract(c) = i { Some(c.name.as_str()) } else { None }).collect();
        for item in &f.items {
            match item {
                Item::Test(t) => out.push(
                    Diagnostic::error("E0702", &f.name, t.pos.line, t.pos.col, format!("test `{}` is outside a `test for` block", t.name))
                        .symbol(&t.name)
                        .fix("move it into `test for <Class> { ... }` in a test file"),
                ),
                Item::TestFor(t) => {
                    if !targets.contains(t.target.as_str()) {
                        out.push(Diagnostic::error("E0101", &f.name, t.target_pos.line, t.target_pos.col, format!("`{}` is not a class or application", t.target)).symbol(&t.target));
                    }
                    if let Some(def) = defined_in.get(t.target.as_str()) {
                        let want = test_path_of(def);
                        // the prelude's own classes (std/...) are not ours to mirror
                        if f.name != want && !def.starts_with("std/") {
                            out.push(
                                Diagnostic::error("E0703", &f.name, t.pos.line, t.pos.col, format!("tests for `{}` belong in `{want}`", t.target))
                                    .symbol(&t.target)
                                    .fix(format!("move this file to `{want}`")),
                            );
                        }
                    }
                    if blocks > 1 || others {
                        out.push(
                            Diagnostic::warning("W0709", &f.name, t.pos.line, t.pos.col, "a test file holds one `test for` block and nothing but imports")
                                .symbol(&t.target)
                                .fix("move it to its own file"),
                        );
                    }
                }
                Item::Fn(d) => out.push(
                    Diagnostic::error("E0701", &f.name, d.pos.line, d.pos.col, format!("function `{}` is outside a class", d.name))
                        .symbol(&d.name)
                        .fix("move it into a `class` in this file"),
                ),
                Item::Contract(c) if !f.external => {
                    for o in &c.ops {
                        bare_primitives(&format!("contract `{}.{}`", c.name, o.name), &o.params, &o.ret, &f.name, &mut out);
                    }
                }
                Item::Class(c) => {
                    // an importer of the contract would otherwise import the implementation's own imports too
                    for r in c.satisfies.iter().filter(|r| declared.contains(r.name.as_str())) {
                        out.push(
                            Diagnostic::error("E0617", &f.name, r.pos.line, r.pos.col, format!("`{}` satisfies `{}`, declared in the same file", c.name, r.name))
                                .symbol(&c.name)
                                .fix(format!("move `{}` to its own file (an `infra` goes in `infra/`)", c.name)),
                        );
                    }
                    for n in c.needs.iter().filter(|n| crate::ty::CAPS.contains(&n.name.as_str())) {
                        out.push(
                            Diagnostic::error("E0620", &f.name, n.pos.line, n.pos.col, format!("`{}` is a capability: a class-level `needs` names contracts", n.name))
                                .symbol(&n.name)
                                .fix(format!("declare `needs {}` on the functions that use it, so each function says whether it reaches outside", n.name)),
                        );
                    }
                    if !f.external && matches!(c.kind, DeclKind::Usecase | DeclKind::Host) {
                        for m in &c.members {
                            if let nerva_parser::Member::Fn(d) = m {
                                // a server handler's `text` parameters are fixed by `http_serve`
                                if d.visibility.is_public() && d.ret.as_ref().is_none_or(|r| r.name != "HttpResponse") {
                                    bare_primitives(&format!("{} `{}.{}`", c.kind.keyword(), c.name, d.name), &d.params, &d.ret, &f.name, &mut out);
                                }
                            }
                        }
                    }
                    match c.kind {
                        DeclKind::Usecase => usecase_rules(c, &f.name, &mut out),
                        DeclKind::Infra => infra_rules(c, &f.name, &mut out),
                        DeclKind::Host => host_rules(c, &f.name, &mut out),
                        DeclKind::Class => plain_class_rule(c, &f.name, &mut out),
                    }
                    let infra = c.kind == DeclKind::Infra; // E0513 and E0516 cover an infra's private helpers and fields
                    for m in &c.members {
                        if let nerva_parser::Member::Fn(d) = m {
                            foreign_rules(c, d, &f.name, &mut out);
                            if !d.visibility.is_public() && !c.satisfies.is_empty() && !infra {
                                let (sym, v) = (format!("{}.{}", c.name, d.name), d.visibility.keyword());
                                out.push(Diagnostic::error("E0610", &f.name, d.pos.line, d.pos.col, format!("`{v}` function in a class that satisfies a contract: contract operations are public")).symbol(&sym).fix(format!("remove `{v}`; move helpers to a plain class")));
                            }
                        }
                        if let nerva_parser::Member::Field(fd) = m {
                            let e = |msg: String, fix: &str| Diagnostic::error("E0707", &f.name, fd.pos.line, fd.pos.col, msg).symbol(format!("{}.{}", c.name, fd.name)).fix(fix);
                            if !c.satisfies.is_empty() && !infra {
                                out.push(e(format!("field `{}` in a class that satisfies a contract: an implementation has no fields", fd.name), "move the state to a plain class with fields, or keep it in `State`"));
                            }
                            if c.members.iter().any(|o| matches!(o, nerva_parser::Member::Fn(g) if g.name == fd.name)) {
                                out.push(e(format!("`{}` is both a field and a function of `{}`", fd.name, c.name), "rename the field or the function"));
                            }
                            if let Some(bad) = forbidden_field_type(&fd.ty) {
                                out.push(e(format!("field `{}` has type {bad}, which cannot live in a field", fd.name), "locks and tasks are not fields; hold them in a function's locals"));
                            }
                        }
                        if let nerva_parser::Member::Test(t) = m {
                            out.push(
                                Diagnostic::error("E0702", &f.name, t.pos.line, t.pos.col, format!("test `{}` is inside a class; tests live in `test for {}`", t.name, c.name))
                                    .symbol(&t.name)
                                    .fix(format!("move it into `test for {} {{ ... }}` in a test file", c.name)),
                            );
                        }
                    }
                    classes += 1;
                    if classes > 1 {
                        out.push(
                            Diagnostic::warning("W0707", &f.name, c.pos.line, c.pos.col, format!("`{}` is not the only class in this file", c.name))
                                .symbol(&c.name)
                                .fix("move it to its own file"),
                        );
                    }
                    if seen.insert(&c.name, ()).is_some() {
                        out.push(Diagnostic::error("E0103", &f.name, c.pos.line, c.pos.col, format!("class `{}` is already defined", c.name)).symbol(&c.name));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// RFC-038 D7 (W0711): in `usecase/`, `infra/` or `host/` a plain class is legal only as a pure helper (no fields, no `needs`);
/// in `domain/` it may hold fields (an entity) but still no `needs`.
fn plain_class_rule(c: &ClassDecl, file: &str, out: &mut Vec<Diagnostic>) {
    let module = module_of(file);
    let Some(folder @ ("domain" | "usecase" | "infra" | "host")) = layer_of(&module) else { return };
    let impure = c.members.iter().any(|m| match m {
        Member::Field(_) => folder != "domain",
        Member::Fn(d) => !d.needs.is_empty(),
        _ => false,
    });
    if impure {
        out.push(
            Diagnostic::warning("W0711", file, c.pos.line, c.pos.col, format!("`{}` is a plain class with needs or fields in `{folder}/`", c.name))
                .symbol(&c.name)
                .fix("use `usecase`, `infra` or `host` (pick by folder), or remove the needs and fields so it is a pure helper"),
        );
    }
}

/// E0510 when the declaration sits outside its kind's folder (RFC-038 D2); a file in a removed folder has E0614 instead.
fn placement(c: &ClassDecl, file: &str, out: &mut Vec<Diagnostic>) {
    // the prelude (`std/`) ships its default infra beside its contracts
    if file.starts_with("std/") {
        return;
    }
    let (kw, folder) = (c.kind.keyword(), folder_of(c.kind).unwrap_or("usecase"));
    let target = placement_target(file, folder);
    match layer_of(&module_of(file)) {
        Some(l) if l == folder => {}
        _ if old_folder(file).is_some() => {}
        _ => {
            let fix = match target {
                Some(t) => format!("`{kw} {}` belongs in `{folder}/`: run `nerva check` to move it to `{t}`", c.name),
                None => format!("`{kw} {}` belongs in `{folder}/`: move the declaration to a file under `{folder}/`", c.name),
            };
            out.push(Diagnostic::error("E0510", file, c.pos.line, c.pos.col, format!("{kw} `{}` is in `{file}`, outside `{folder}/`", c.name)).symbol(&c.name).fix(fix))
        }
    }
}

/// RFC-038 D4: an `infra` implements a contract, holds no state and has no parent; helpers are private.
fn infra_rules(c: &ClassDecl, file: &str, out: &mut Vec<Diagnostic>) {
    let at = |code: &str, pos: Pos, msg: String| Diagnostic::error(code, file, pos.line, pos.col, msg).symbol(&c.name);
    placement(c, file, out);
    if c.satisfies.is_empty() {
        out.push(at("E0516", c.pos, format!("infra `{}` satisfies no contract", c.name)).fix("declare a contract in `domain/` and add `satisfies <Contract>`; an infra implements one"));
    }
    let fix = "state lives behind a contract (keep it in `State`); an infra does not extend and has no protected members";
    for m in &c.members {
        match m {
            Member::Field(fd) => out.push(at("E0513", fd.pos, format!("infra `{}` has a field `{}`: an infra holds no state", c.name, fd.name)).fix(fix)),
            Member::Fn(d) if d.visibility == Visibility::Protected => {
                out.push(at("E0513", d.pos, format!("infra `{}` has a protected function `{}`: nothing extends an infra", c.name, d.name)).fix(fix))
            }
            _ => {}
        }
    }
    if let (Some(parent), Some(pos)) = (&c.extends, c.extends_pos) {
        out.push(at("E0513", pos, format!("infra `{}` extends `{parent}`: an infra has no parent", c.name)).fix(fix));
    }
}

/// RFC-038 D3: a `host` is an entry point: `run` is its only public function; it holds no state, has no parent and implements nothing.
fn host_rules(c: &ClassDecl, file: &str, out: &mut Vec<Diagnostic>) {
    let at = |code: &str, pos: Pos, msg: String| Diagnostic::error(code, file, pos.line, pos.col, msg).symbol(&c.name);
    placement(c, file, out);
    if !c.members.iter().any(|m| matches!(m, Member::Fn(d) if d.name == "run" && d.visibility.is_public())) {
        out.push(at("E0517", c.pos, format!("host `{}` has no public `run`", c.name)).fix("add `fn run() -> ...`; a host starts through its `run`"));
    }
    let fix = "a host holds no state, has no parent and implements nothing; keep state behind a contract";
    for m in &c.members {
        match m {
            Member::Field(fd) => out.push(at("E0513", fd.pos, format!("host `{}` has a field `{}`: a host holds no state", c.name, fd.name)).fix(fix)),
            Member::Fn(d) if d.visibility == Visibility::Protected => {
                out.push(at("E0513", d.pos, format!("host `{}` has a protected function `{}`: nothing extends a host", c.name, d.name)).fix(fix))
            }
            Member::Fn(d) if d.name != "run" && d.visibility.is_public() => out.push(
                at("E0517", d.pos, format!("host `{}` has a public function `{}`: `run` is its only public function", c.name, d.name)).fix("make it `private`; a host has `run` as its only public function"),
            ),
            _ => {}
        }
    }
    if let (Some(parent), Some(pos)) = (&c.extends, c.extends_pos) {
        out.push(at("E0513", pos, format!("host `{}` extends `{parent}`: a host has no parent", c.name)).fix(fix));
    }
    for s in &c.satisfies {
        out.push(at("E0513", s.pos, format!("host `{}` satisfies `{}`: a host is not an implementation", c.name, s.name)).fix(fix));
    }
}

/// RFC-038 D3: what a `usecase` must and must not hold, and where it lives.
fn usecase_rules(c: &ClassDecl, file: &str, out: &mut Vec<Diagnostic>) {
    let at = |code: &str, pos: Pos, msg: String| Diagnostic::error(code, file, pos.line, pos.col, msg).symbol(&c.name);
    placement(c, file, out);
    if c.description.as_deref().is_none_or(|d| d.trim().is_empty()) {
        out.push(at("E0511", c.pos, format!("usecase `{}` has no description", c.name)).fix(format!("add the description string after the name: `usecase {} \"what it does\" {{`", c.name)));
    }
    if !c.members.iter().any(|m| matches!(m, Member::Fn(d) if d.name == "run" && d.visibility.is_public())) {
        out.push(at("E0512", c.pos, format!("usecase `{}` has no public `run`", c.name)).fix("add `fn run(...)`, or make the logic a function of another usecase"));
    }
    let fix = "state lives behind a contract; compose instead of extending; a usecase is not a contract";
    for m in &c.members {
        match m {
            Member::Field(fd) => out.push(at("E0513", fd.pos, format!("usecase `{}` has a field `{}`: a usecase holds no state", c.name, fd.name)).fix(fix)),
            Member::Fn(d) if d.visibility == Visibility::Protected => {
                out.push(at("E0513", d.pos, format!("usecase `{}` has a protected function `{}`: nothing extends a usecase", c.name, d.name)).fix(fix))
            }
            _ => {}
        }
    }
    for m in &c.members {
        if let Member::Fn(d) = m {
            if d.name != "run" && d.visibility.is_public() {
                out.push(at("E0625", d.pos, format!("usecase `{}` has a public `{}`: a usecase is one functionality, its only public function is `run`", c.name, d.name)).fix("make it `private fn`, or move it to its own usecase if callers need it"));
            }
        }
    }
    for m in &c.members {
        if let Member::Fn(d) = m {
            let http = d.ret.as_ref().is_some_and(names_http) || d.params.iter().any(|p| names_http(&p.ty));
            if http || d.needs.iter().any(|n| n.name == "HttpReply") {
                out.push(at("E0624", d.pos, format!("usecase `{}` speaks HTTP in `{}`: a usecase takes and returns domain values", c.name, d.name)).fix("move the request routing and the `HttpResponse` into a `host` (`host/`); the host calls this usecase's `run` and maps the result"));
            }
        }
    }
    if let (Some(parent), Some(pos)) = (&c.extends, c.extends_pos) {
        out.push(at("E0513", pos, format!("usecase `{}` extends `{parent}`: a usecase has no parent", c.name)).fix(fix));
    }
    for s in &c.satisfies {
        out.push(at("E0513", s.pos, format!("usecase `{}` satisfies `{}`: a usecase is not an implementation", c.name, s.name)).fix(fix));
    }
}

fn names_http(t: &TypeRef) -> bool {
    t.name == "HttpResponse" || t.args.iter().any(names_http)
}

/// A lock or a task handle: shared between tasks by design, so not a plain field (RFC-035 D2.6).
fn forbidden_field_type(t: &TypeRef) -> Option<&str> {
    if ["Mutex", "RwLock", "Handle"].contains(&t.name.as_str()) {
        return Some(&t.name);
    }
    t.args.iter().find_map(forbidden_field_type)
}

/// RFC-038 D9, E0519: a package exports `infra`, `contract` and `type`, never a `usecase` or a `host` (a use case is
/// implementation, not an interface). The package model has no export list, so the exported surface is every file the
/// package ships: the files of a package the program imports (`external`), and, when `own_package` (the project's
/// `nerva.toml` has a `[package]`), the project's own files outside `tests/`, which `nerva package` leaves out.
pub fn package_exports(p: &Program, own_package: bool) -> Vec<Diagnostic> {
    let mut out = vec![];
    for f in p.files.iter().filter(|f| f.external || (own_package && !f.name.starts_with("tests/"))) {
        for c in f.items.iter().filter_map(|i| if let Item::Class(c) = i { Some(c) } else { None }) {
            if c.kind == DeclKind::Usecase || c.kind == DeclKind::Host {
                let kw = c.kind.keyword();
                out.push(
                    Diagnostic::error("E0519", &f.name, c.pos.line, c.pos.col, format!("a package exports {kw} `{}`: only `infra`, `contract` and `type` are exportable", c.name))
                        .symbol(&c.name)
                        .fix("export a `contract` and an `infra` that satisfies it; keep the usecase or host in the application that uses the package"),
                );
            }
        }
    }
    out
}

/// W0712: a parameter or a result of a contract operation or of a public usecase or host function that is a bare
/// `integer`, `decimal` or `text` (also as the element of a `List` or `Option`, or the `Ok` side of a `Result`): say what it means.
fn bare_primitives(owner: &str, params: &[Param], ret: &Option<TypeRef>, file: &str, out: &mut Vec<Diagnostic>) {
    fn bare(t: &TypeRef) -> Option<&str> {
        match (t.name.as_str(), t.args.first()) {
            ("integer" | "decimal" | "text", None) => Some(t.name.as_str()),
            ("List" | "Option" | "Result", Some(a)) => bare(a),
            _ => None,
        }
    }
    for p in params.iter().filter(|p| p.name != "self") {
        if let Some(prim) = bare(&p.ty) {
            let name: String = p.name.split('_').map(|w| w.chars().next().map(|c| c.to_uppercase().collect::<String>() + &w[c.len_utf8()..]).unwrap_or_default()).collect();
            out.push(
                Diagnostic::warning("W0712", file, p.pos.line, p.pos.col, format!("`{}: {prim}` in {owner} does not say what it means", p.name))
                    .symbol(&p.name)
                    .fix(format!("declare a type for it (`type {name} = {prim}`) and use `{name}`; build one with `{name}(x)`, unwrap it with `raw(x)`")),
            );
        }
    }
    if let Some(prim) = ret.as_ref().and_then(bare) {
        let pos = ret.as_ref().map_or(Pos { line: 1, col: 1 }, |r| r.pos);
        out.push(
            Diagnostic::warning("W0712", file, pos.line, pos.col, format!("the result of {owner} is a bare {prim}: say what it means"))
                .fix(format!("declare a type for the result (`type Name = {prim}`) and return it")),
        );
    }
}
