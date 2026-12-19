//! What `nerva check` says about the blueprints an app adopted together (RFC-055): E0629 (a `requires` nothing meets), E0638
//! (two blueprints provide one contract and the app picked neither), E0639 (two own one path), E0640 (an `includes` that is
//! not adopted). They read each blueprint's pinned `BLUEPRINT.json`; one that cannot be read is E0628's business.
use nerva_diagnostics::Diagnostic;
use nerva_parser::{Item, Program};
use std::path::Path;

fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
}

pub fn checks(dir: &Path, program: &Program) -> Vec<Diagnostic> {
    let usages: Vec<(String, serde_json::Value)> = crate::project::blueprint_usages(dir).into_iter().filter_map(|(n, u)| Some((n, u.ok()?))).collect();
    let (picks, adopted) = (crate::project::picks(dir), crate::project::adopted(dir));
    let provides = |u: &serde_json::Value| -> Vec<String> { u["provides"].as_array().into_iter().flatten().filter_map(|p| p["contract"].as_str().map(String::from)).collect() };
    let bound: Vec<&str> = program.files.iter().filter(|f| !f.external && f.name.starts_with("composition/")).flat_map(|f| &f.items).filter_map(|i| if let Item::Application(a) = i { Some(a) } else { None }).flat_map(|a| a.binds.iter().map(|b| b.contract.as_str())).collect();
    let mut out = vec![];
    let at = |code: &str, m: String, fix: String| Diagnostic::error(code, "nerva.toml", 1, 1, m).fix(fix);
    for (name, u) in &usages {
        for c in strings(&u["requires"]) {
            if !bound.contains(&c.as_str()) && !usages.iter().any(|(_, o)| provides(o).contains(&c)) {
                out.push(at("E0629", format!("blueprint `{name}` requires the contract `{c}`, which no adopted blueprint provides and the app's composition does not bind"), format!("adopt a blueprint that provides `{c}`, or add `bind {c} to <your class>` to composition/main.nrv")));
            }
        }
        for inc in strings(&u["includes"]) {
            let Some((_, n, _)) = crate::registry::parse_ref(&inc) else { continue };
            if !adopted.iter().any(|a| a.0 == n) {
                out.push(at("E0640", format!("blueprint `{name}` includes `{inc}`, which is not adopted"), format!("run `nerva blueprint add {inc} {}`", dir.display())));
            }
        }
    }
    let mut contracts: Vec<String> = usages.iter().flat_map(|(_, u)| provides(u)).collect();
    contracts.sort();
    contracts.dedup();
    for c in contracts {
        let who: Vec<&str> = usages.iter().filter(|(_, u)| provides(u).contains(&c)).map(|(n, _)| n.as_str()).collect();
        if who.len() > 1 && !picks.get(&c).is_some_and(|p| who.contains(&p.as_str())) {
            out.push(at("E0638", format!("blueprints {} each provide the contract `{c}` and the app does not say which one to use", who.join(" and ")), format!("add `[bind] {c} = \"<{}>\"` to nerva.toml (or adopt with `--bind={c}`)", who.join("|"))));
        }
    }
    let mut paths: Vec<(String, &str)> = usages.iter().flat_map(|(n, u)| strings(&u["owns"]["paths"]).into_iter().map(move |p| (p, n.as_str()))).collect();
    paths.sort();
    for w in paths.windows(2) {
        if w[0].0 == w[1].0 && w[0].1 != w[1].1 && !out.iter().any(|d| d.code == "E0639" && d.message.contains(&format!("`{}`", w[0].0))) {
            out.push(at("E0639", format!("blueprints `{}` and `{}` both own the path `{}`", w[0].1, w[1].1, w[0].0), format!("detach one of them (`nerva blueprint detach <name> {}`), or move the file", dir.display())));
        }
    }
    out
}
