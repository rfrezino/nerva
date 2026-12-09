use crate::load::user_files;
use crate::output::emit;
use serde_json::{json, Value};
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, json, raw: c_raw, prog, failed, diags, sources: c_sources, .. } = c;
    let flag = |p: &str| args.iter().find_map(|a| a.strip_prefix(p).map(String::from));
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let only = if args.iter().any(|a| a == "--affected") {
        let Some(changed) = flag("--changed=") else {
            eprintln!("--affected needs --changed=<symbol,...>");
            return 2;
        };
        let changed: Vec<String> = changed.split(',').filter(|s| !s.is_empty()).map(String::from).collect();
        Some({
            let user = user_files(&prog);
            nerva_check::graph::affected(&user, &nerva_check::graph::build(&user), &changed)
        })
    } else {
        None
    };
    let user = user_files(&prog);
    let g = nerva_check::graph::build(&user);
    let cats = nerva_check::graph::categories(&g);
    let scopes = nerva_check::graph::scopes(&c_raw, &g);
    let mut only = only;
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
    let results: Vec<Value> = results
        .into_iter()
        .map(|r| {
            let mut v = serde_json::to_value(&r).unwrap();
            v["category"] = json!(cats.get(r.name.as_str()).copied().unwrap_or("pure"));
            v["scope"] = json!(scopes.get(r.name.as_str()).copied().unwrap_or("unit"));
            v
        })
        .collect();
    emit(json, diags, Some(json!(results)));
    bad as i32
}
