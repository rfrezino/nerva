use nerva_diagnostics::Diagnostic;
use nerva_parser::{DeclKind, Item, Member, Param, Program, TypeRef};

/// What a blueprint leaves for the app (RFC-053).
pub enum Slot {
    /// A contract the app implements with an `infra` class that the blueprint's composition binds.
    Contract { contract: String, class: String },
    /// A `usecase` class the app writes in `usecase/` and the blueprint's host calls by name; `ops` are the
    /// signatures (`name(a: T) -> R`) of the blueprint's starter class, which the app's class must have.
    Usecase { class: String, ops: Vec<String> },
}

fn ty(t: &TypeRef) -> String {
    if t.args.is_empty() { t.name.clone() } else { format!("{}<{}>", t.name, t.args.iter().map(ty).collect::<Vec<_>>().join(", ")) }
}

/// `name(a: T, b: U) -> R`, the one spelling used in messages, manifests and `BLUEPRINT.json`.
pub fn signature(name: &str, params: &[Param], ret: &Option<TypeRef>) -> String {
    format!("{}({}){}", name, params.iter().map(|a| format!("{}: {}", a.name, ty(&a.ty))).collect::<Vec<_>>().join(", "), ret.as_ref().map(|r| format!(" -> {}", ty(r))).unwrap_or_default())
}

/// The public functions of the non-external `usecase` class `class`, as signatures (empty when there is none).
pub fn usecase_signatures(p: &Program, class: &str) -> Vec<(String, String)> {
    let found = p.files.iter().flat_map(|f| &f.items).find_map(|i| match i {
        Item::Class(c) if c.kind == DeclKind::Usecase && c.name == class => Some(c),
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

/// E0622: a slot of the blueprint this project was scaffolded from is not filled by a class of its own.
pub fn slots(p: &Program, slots: &[Slot]) -> Vec<Diagnostic> {
    let mut out = vec![];
    for s in slots {
        match s {
            Slot::Contract { contract, class } => out.extend(contract_slot(p, contract, class)),
            Slot::Usecase { class, ops } => out.extend(usecase_slot(p, class, ops)),
        }
    }
    out
}

fn contract_slot(p: &Program, contract: &str, class: &str) -> Option<Diagnostic> {
    let filled = p.files.iter().filter(|f| !f.external).flat_map(|f| &f.items).any(|i| matches!(i, Item::Class(c) if c.satisfies.iter().any(|r| r.name == contract)));
    if filled {
        return None;
    }
    let found = p.files.iter().find_map(|f| f.items.iter().find_map(|i| match i {
        Item::Contract(c) if c.name == contract => Some((f.name.clone(), c)),
        _ => None,
    }));
    let (file, line, col, sigs) = match found {
        Some((f, c)) => (f, c.pos.line, c.pos.col, c.ops.iter().map(|o| signature(&o.name, &o.params, &o.ret)).collect::<Vec<_>>().join("; ")),
        None => ("nerva.toml".into(), 1, 1, String::new()),
    };
    let msg = format!("slot `{contract}` has no class that satisfies it: write `infra {class} satisfies {contract}` in `infra/` (signatures: {sigs})");
    Some(Diagnostic::error("E0622", &file, line, col, msg).symbol(class).fix(format!("add `infra {class} satisfies {contract}` implementing every operation of the contract")))
}

fn usecase_slot(p: &Program, class: &str, ops: &[String]) -> Vec<Diagnostic> {
    let all = ops.join("; ");
    let class_decl = p.files.iter().filter(|f| !f.external).find_map(|f| f.items.iter().find_map(|i| match i {
        Item::Class(c) if c.kind == DeclKind::Usecase && c.name == class => Some((f.name.clone(), c)),
        _ => None,
    }));
    let Some((file, c)) = class_decl else {
        let msg = format!("slot `{class}` is not written: add `usecase {class} \"<what it does>\"` in `usecase/` with these functions: {all}");
        return vec![Diagnostic::error("E0622", "nerva.toml", 1, 1, msg).symbol(class).fix(format!("write `usecase {class}` in `usecase/` with: {all}"))];
    };
    let mut out = vec![];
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
            let msg = format!("slot `{class}`: function `{name}` {what}; the blueprint's host calls `{sig}`");
            out.push(Diagnostic::error("E0622", &file, line, col, msg).symbol(class).fix(format!("write `fn {sig}` in `usecase {class}`")));
        }
    }
    out
}
