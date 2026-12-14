//! `nerva usecases <path>`: the business cases of a project, one entry each, for someone who reads what the system
//! does and not how it is built. Read-only: it only reads what `check` already computed (descriptions, signatures,
//! the call graph and the tests declared for each usecase).
use super::Ctx;
use crate::ir::signature;
use crate::load::user_files;
use crate::output::emit;
use nerva_check::graph::{build, callees, callers};
use nerva_parser::{description_text, DeclKind, Item};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, json, raw, prog, failed, diags, .. } = c;
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let user = user_files(&prog);
    let g = build(&user);
    let kind_of = |class: &str| g.kinds.get(&format!("class:{class}")).cloned().unwrap_or_else(|| "class".into());
    let mut found: Vec<Value> = vec![];
    for f in raw.files.iter().filter(|f| !f.external) {
        for item in &f.items {
            let Item::Class(cl) = item else { continue };
            if cl.kind != DeclKind::Usecase {
                continue;
            }
            let prefix = format!("{}.", cl.name);
            let fns: Vec<&nerva_parser::FnDecl> = user.files.iter().flat_map(|u| &u.items).filter_map(|i| if let Item::Fn(d) = i { Some(d) } else { None }).filter(|d| d.name.starts_with(&prefix)).collect();
            let entry = fns.iter().find(|d| d.name == format!("{}.run", cl.name));
            let needs: BTreeSet<String> = fns.iter().filter(|d| d.visibility.keyword() == "public").flat_map(|d| d.needs.iter().map(|n| n.name.clone())).collect();
            let class_of = |n: &str| n.strip_prefix("fn:").unwrap_or(n).split('.').next().unwrap_or_default().to_string();
            let used_by: BTreeSet<(String, String)> = fns.iter().flat_map(|d| callers(&g, &format!("fn:{}", d.name))).map(|n| class_of(&n)).filter(|n| *n != cl.name).map(|n| (kind_of(&n), n)).collect();
            let calls: BTreeSet<String> = fns.iter().flat_map(|d| callees(&g, &format!("fn:{}", d.name))).map(|n| class_of(&n)).filter(|n| *n != cl.name && kind_of(n) == "usecase").collect();
            let mut tests: Vec<String> = user.files.iter().flat_map(|u| &u.items).filter_map(|i| if let Item::Test(t) = i { Some(t) } else { None }).filter(|t| t.target.as_deref() == Some(cl.name.as_str())).map(|t| t.name.split(" [row ").next().unwrap_or(&t.name).to_string()).collect();
            tests.sort();
            tests.dedup();
            let sig = entry.map(|d| signature(d));
            found.push(json!({
                "name": cl.name,
                "description": cl.description.as_deref().map(description_text).unwrap_or_default(),
                "file": f.name,
                "takes": sig.as_ref().map(|s| s["params"].clone()).unwrap_or(json!([])),
                "gives": sig.as_ref().map(|s| s["returns"].clone()).unwrap_or(Value::Null),
                "needs": needs,
                "calls": calls,
                "used_by": used_by.iter().map(|(k, n)| json!({"name": n, "kind": k})).collect::<Vec<_>>(),
                "tests": tests,
            }));
        }
    }
    found.sort_by(|a, b| (a["file"].as_str(), a["name"].as_str()).cmp(&(b["file"].as_str(), b["name"].as_str())));
    if json {
        emit(true, diags, Some(json!({"usecases": found})));
    } else {
        emit(false, diags, None);
        let md = args.iter().any(|a| a == "--format=markdown");
        print!("{}", if md { markdown(&found) } else { text(&found) });
    }
    0
}

fn names(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(|x| x.as_str().map(String::from).unwrap_or_else(|| format!("{}: {}", x["name"].as_str().unwrap_or_default(), x["type"].as_str().unwrap_or_default()))).collect()
}

fn used_by(u: &Value) -> Vec<String> {
    u["used_by"].as_array().into_iter().flatten().map(|x| format!("{} ({})", x["name"].as_str().unwrap_or_default(), x["kind"].as_str().unwrap_or_default())).collect()
}

fn text(found: &[Value]) -> String {
    if found.is_empty() {
        return "no usecases\n".into();
    }
    let mut out = String::new();
    for u in found {
        out += &format!("{}  ({})\n  {}\n", u["name"].as_str().unwrap(), u["file"].as_str().unwrap(), u["description"].as_str().unwrap().replace('\n', "\n  "));
        let row = |label: &str, v: Vec<String>| if v.is_empty() { String::new() } else { format!("  {label:<8}{}\n", v.join(", ")) };
        out += &row("takes", names(&u["takes"]));
        out += &row("gives", u["gives"].as_str().map(|s| vec![s.to_string()]).unwrap_or_default());
        out += &row("needs", names(&u["needs"]));
        out += &row("calls", names(&u["calls"]));
        out += &row("used by", used_by(u));
        let tests = names(&u["tests"]);
        out += &format!("  tests   ({})\n", tests.len());
        tests.iter().for_each(|t| out += &format!("    {t}\n"));
        out += "\n";
    }
    out
}

fn markdown(found: &[Value]) -> String {
    let mut out = String::from("# Use cases\n\n");
    if found.is_empty() {
        return out + "No usecases.\n";
    }
    for u in found {
        out += &format!("## {}\n\n{}\n\n", u["name"].as_str().unwrap(), u["description"].as_str().unwrap());
        let row = |label: &str, v: Vec<String>| if v.is_empty() { String::new() } else { format!("- **{label}:** {}\n", v.join(", ")) };
        out += &row("Takes", names(&u["takes"]));
        out += &row("Gives", u["gives"].as_str().map(|s| vec![s.to_string()]).unwrap_or_default());
        out += &row("Needs", names(&u["needs"]));
        out += &row("Calls", names(&u["calls"]));
        out += &row("Used by", used_by(u));
        out += &format!("- **Tests ({}):**\n", names(&u["tests"]).len());
        names(&u["tests"]).iter().for_each(|t| out += &format!("  - {t}\n"));
        out += &format!("- Source: `{}`\n\n", u["file"].as_str().unwrap());
    }
    out
}
