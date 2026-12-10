use crate::load::user_files;
use crate::output::emit;
use nerva_parser::Item;
use serde_json::{json, Value};
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, json, prog, failed, diags, sources: c_sources, .. } = c;
    let flag = |p: &str| args.iter().find_map(|a| a.strip_prefix(p).map(String::from));
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let user = user_files(&prog);
    let g = nerva_check::graph::build(&user);
    let mut only: Option<Vec<String>> = None;
    if args.iter().any(|a| a == "--affected") {
        let Some(changed) = flag("--changed=") else {
            eprintln!("--affected needs --changed=<symbol,...>");
            return 2;
        };
        let changed: Vec<String> = changed.split(',').filter(|s| !s.is_empty()).map(String::from).collect();
        let hit = nerva_check::graph::affected(&user, &g, &changed);
        if hit.is_empty() {
            eprintln!("no tests affected");
        }
        only = Some(hit);
    }
    if let Some(ids) = flag("--test=") {
        let known: Vec<String> = user.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Test(t) = i { Some(t.id()) } else { None }).collect();
        // an id may itself contain commas: a value that is exactly one known id is taken whole
        let ids: Vec<String> = if known.contains(&ids) { vec![ids] } else { ids.split(',').filter(|s| !s.is_empty()).map(String::from).collect() };
        if let Some(bad) = ids.iter().find(|i| !known.contains(i)) {
            eprintln!("unknown test id `{bad}`");
            return 2;
        }
        only = Some(match only {
            Some(pool) => pool.into_iter().filter(|n| ids.contains(n)).collect(),
            None => ids,
        });
    }
    let cats = nerva_check::graph::categories(&g);
    let scopes = nerva_check::graph::scopes(&user, &g);
    for (flag_name, map, allowed) in [("--category=", &cats, &["pure", "unpure"][..]), ("--scope=", &scopes, &["unit", "integration", "acceptance"][..])] {
        let Some(want) = flag(flag_name) else { continue };
        if !allowed.contains(&want.as_str()) {
            eprintln!("{} must be one of {}, not `{want}`", &flag_name[..flag_name.len() - 1], allowed.join("|"));
            return 2;
        }
        let pool: Vec<String> = only.unwrap_or_else(|| map.keys().cloned().collect());
        only = Some(pool.into_iter().filter(|n| map.get(n.as_str()).is_some_and(|k| *k == want)).collect());
    }
    let results = nerva_interp::run_tests(&prog, only.as_deref(), &c_sources);
    let bad = results.iter().any(|r| r.status == "fail");
    if !json {
        emit(false, diags, None);
        for r in &results {
            println!("{} {}", if r.status == "pass" { "PASS" } else { "FAIL" }, r.id);
            if let Some(m) = &r.message {
                m.lines().for_each(|l| println!("    {l}"));
            }
        }
        let failed = results.iter().filter(|r| r.status == "fail").count();
        println!("{} passed, {failed} failed", results.len() - failed);
        return bad as i32;
    }
    let results: Vec<Value> = results
        .into_iter()
        .map(|r| {
            let mut v = serde_json::to_value(&r).unwrap();
            v["category"] = json!(cats.get(r.id.as_str()).copied().expect("every test has a category"));
            v["scope"] = json!(scopes.get(r.id.as_str()).copied().expect("every test has a scope"));
            v
        })
        .collect();
    emit(json, diags, Some(json!(results)));
    bad as i32
}
