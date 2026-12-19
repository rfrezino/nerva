use nerva_diagnostics::Diagnostic;
use nerva_parser::{ClassDecl, DeclKind, Item, Member, Param, Program, TypeRef};

/// What a blueprint leaves for the app (RFC-053, RFC-055). `prefix` is the blueprint's package name: it is in the id.
pub enum Slot {
    /// A contract the app implements with an `infra` class that the blueprint's composition binds.
    Contract { prefix: String, contract: String, class: String },
    /// A `usecase` class the app writes in `usecase/` and the blueprint's host calls by name; `ops` are the
    /// signatures (`name(a: T) -> R`) of the blueprint's starter class, which the app's class must have.
    Usecase { prefix: String, class: String, ops: Vec<String> },
    /// A plain `class` the blueprint ships in an editable file (a table of routes) and the app must keep, with these public functions.
    Class { prefix: String, class: String, ops: Vec<String> },
}

fn ty(t: &TypeRef) -> String {
    if t.args.is_empty() { t.name.clone() } else { format!("{}<{}>", t.name, t.args.iter().map(ty).collect::<Vec<_>>().join(", ")) }
}

/// `name(a: T, b: U) -> R`, the one spelling used in messages, manifests and `BLUEPRINT.json`.
pub fn signature(name: &str, params: &[Param], ret: &Option<TypeRef>) -> String {
    format!("{}({}){}", name, params.iter().map(|a| format!("{}: {}", a.name, ty(&a.ty))).collect::<Vec<_>>().join(", "), ret.as_ref().map(|r| format!(" -> {}", ty(r))).unwrap_or_default())
}

/// The public functions of the non-external class `class` of `kind`, as signatures (empty when there is none).
pub fn class_signatures(p: &Program, kind: DeclKind, class: &str) -> Vec<(String, String)> {
    let found = p.files.iter().flat_map(|f| &f.items).find_map(|i| match i {
        Item::Class(c) if c.kind == kind && c.name == class => Some(c),
        _ => None,
    });
    let Some(c) = found else { return vec![] };
    c.members.iter().filter_map(|m| match m {
        Member::Fn(f) if f.visibility.is_public() => Some((f.name.clone(), signature(&f.name, &f.params, &f.ret))),
        _ => None,
    }).collect()
}

/// Splits `name(a: T, b: List<U>) -> R` into the name, the parameter types and the result type (`unit` when none).
fn parse(sig: &str) -> Option<(String, Vec<String>, String)> {
    let (name, rest) = sig.split_once('(')?;
    let close = rest.rfind(')')?;
    let (mut depth, mut cur, mut params) = (0, String::new(), vec![]);
    for ch in rest[..close].chars() {
        match ch {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                params.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    params.push(cur);
    let types = params.iter().filter(|p| !p.trim().is_empty()).map(|p| p.split_once(':').map_or(p.as_str(), |(_, t)| t).split_whitespace().collect::<String>()).collect();
    let ret = rest[close + 1..].trim().strip_prefix("->").map_or("unit".to_string(), |r| r.split_whitespace().collect());
    Some((name.trim().into(), types, ret))
}

impl Slot {
    /// The id a declaration names after `fills`: the blueprint's name and the snake_case of the slot's class (`site.site_pages`).
    pub fn id(&self) -> String {
        match self {
            Slot::Contract { prefix, class, .. } | Slot::Usecase { prefix, class, .. } | Slot::Class { prefix, class, .. } => format!("{prefix}.{}", crate::snake_case(class)),
        }
    }
}

/// E0622: a slot of the blueprint this project was scaffolded from is not covered by a declaration that says `fills <id>`
/// (only when `enforce`: the blueprint itself ships starters and is not an app). E0626: `fills` names no slot. E0627: two
/// declarations fill one slot.
pub fn slots(p: &Program, slots: &[Slot], enforce: bool) -> Vec<Diagnostic> {
    let mut out = vec![];
    let fillers: Vec<(&str, &ClassDecl)> = p.files.iter().filter(|f| !f.external).flat_map(|f| f.items.iter().filter_map(move |i| match i {
        Item::Class(c) if c.fills.is_some() => Some((f.name.as_str(), c)),
        _ => None,
    })).collect();
    let ids: Vec<String> = slots.iter().map(Slot::id).collect();
    let mut seen: Vec<&str> = vec![];
    for (file, c) in &fillers {
        let id = c.fills.as_deref().unwrap_or_default();
        let at = c.fills_pos.unwrap_or(c.pos);
        if !ids.iter().any(|i| i == id) {
            let known = if ids.is_empty() { "this project has no blueprint slots".to_string() } else { format!("the slots are: {}", ids.join(", ")) };
            out.push(Diagnostic::error("E0626", file, at.line, at.col, format!("`{}` fills `{id}`, which is no slot of the blueprint ({known})", c.name)).symbol(&c.name).fix("name one of the blueprint's slots with its blueprint prefix (`<blueprint>.<slot>`), or drop `fills`"));
        } else if seen.contains(&id) {
            out.push(Diagnostic::error("E0627", file, at.line, at.col, format!("`{}` fills `{id}`, which another declaration already fills", c.name)).symbol(&c.name).fix("a slot has one filler: drop `fills` from one of them"));
        }
        seen.push(id);
    }
    if enforce {
        for s in slots {
            match s {
                Slot::Contract { contract, class, .. } => out.extend(contract_slot(p, contract, class, &s.id(), &fillers)),
                Slot::Usecase { class, ops, .. } => out.extend(class_slot(p, DeclKind::Usecase, class, ops, &s.id(), &fillers)),
                Slot::Class { class, ops, .. } => out.extend(class_slot(p, DeclKind::Class, class, ops, &s.id(), &fillers)),
            }
        }
    }
    out
}

fn contract_slot(p: &Program, contract: &str, class: &str, id: &str, fillers: &[(&str, &ClassDecl)]) -> Option<Diagnostic> {
    if let Some((file, c)) = fillers.iter().find(|(_, c)| c.fills.as_deref() == Some(id)) {
        if c.satisfies.iter().any(|r| r.name == contract) {
            return None;
        }
        let msg = format!("`{}` fills slot `{id}` but does not satisfy `{contract}`", c.name);
        return Some(Diagnostic::error("E0622", file, c.pos.line, c.pos.col, msg).symbol(&c.name).fix(format!("add `satisfies {contract}` and implement every operation")));
    }
    let found = p.files.iter().find_map(|f| f.items.iter().find_map(|i| match i {
        Item::Contract(c) if c.name == contract => Some((f.name.clone(), c)),
        _ => None,
    }));
    let (file, line, col, sigs) = match found {
        Some((f, c)) => (f, c.pos.line, c.pos.col, c.ops.iter().map(|o| signature(&o.name, &o.params, &o.ret)).collect::<Vec<_>>().join("; ")),
        None => ("nerva.toml".into(), 1, 1, String::new()),
    };
    let msg = format!("slot `{id}` has no declaration that fills it: write `infra {class} satisfies {contract} fills {id}` in `infra/` (signatures: {sigs})");
    Some(Diagnostic::error("E0622", &file, line, col, msg).symbol(class).fix(format!("add `infra {class} satisfies {contract} fills {id}` implementing every operation of the contract")))
}

fn class_slot(p: &Program, kind: DeclKind, class: &str, ops: &[String], id: &str, fillers: &[(&str, &ClassDecl)]) -> Vec<Diagnostic> {
    let kw = kind.keyword();
    let (desc, folder) = if kind == DeclKind::Usecase { (" \"<what it does>\"", " in `usecase/`") } else { ("", "") };
    let all = ops.join("; ");
    let class_decl = p.files.iter().filter(|f| !f.external).find_map(|f| f.items.iter().find_map(|i| match i {
        Item::Class(c) if c.kind == kind && c.name == class => Some((f.name.clone(), c)),
        _ => None,
    }));
    let Some((file, c)) = class_decl else {
        let msg = format!("slot `{id}` is not written: add `{kw} {class}{desc} fills {id}`{folder} with these functions: {all}");
        return vec![Diagnostic::error("E0622", "nerva.toml", 1, 1, msg).symbol(class).fix(format!("write `{kw} {class} fills {id}`{folder} with: {all}"))];
    };
    let mut out = vec![];
    if c.fills.as_deref() != Some(id) && !fillers.iter().any(|(_, f)| f.fills.as_deref() == Some(id)) {
        let msg = format!("`{class}` is slot `{id}` but does not say so: add `fills {id}` to its header");
        out.push(Diagnostic::error("E0622", &file, c.pos.line, c.pos.col, msg).symbol(class).fix(format!("write `{kw} {class}{desc} fills {id} {{`")));
    }
    for sig in ops {
        let Some((name, want_params, want_ret)) = parse(sig) else { continue };
        let fns = c.members.iter().filter_map(|m| match m {
            Member::Fn(f) if f.name == name && f.visibility.is_public() => Some(f),
            _ => None,
        });
        let ok = fns.clone().any(|f| {
            let ret = f.ret.as_ref().map_or("unit".to_string(), ty);
            f.params.iter().map(|a| ty(&a.ty).split_whitespace().collect::<String>()).collect::<Vec<_>>() == want_params && ret.split_whitespace().collect::<String>() == want_ret
        });
        if !ok {
            let (line, col, what) = match fns.clone().next() {
                Some(f) => (f.pos.line, f.pos.col, "has other parameters or result"),
                None => (c.pos.line, c.pos.col, "is missing"),
            };
            let msg = format!("slot `{class}`: function `{name}` {what}; the blueprint needs `{sig}`");
            out.push(Diagnostic::error("E0622", &file, line, col, msg).symbol(class).fix(format!("write `fn {sig}` in `{kw} {class}`")));
        }
    }
    out
}
