use crate::load::user_files;
use crate::output::emit;
use nerva_interp::{Coverage, Metric};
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
    // `--coverage` alone measures in full; `--coverage=N` also fails when a metric is under N percent. Without it the text
    // output still ends with the summary and the first misses (measuring costs nothing), so an untested rule is never hidden.
    let explicit = args.iter().any(|a| a == "--coverage" || a.starts_with("--coverage="));
    let want_cov = explicit || !json;
    let min = match flag("--coverage=").map(|n| n.parse::<u32>().ok().filter(|n| *n <= 100)) {
        Some(None) => {
            eprintln!("--coverage=<N> needs a whole number from 0 to 100");
            return 2;
        }
        other => other.flatten(),
    };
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
    let cats = nerva_check::graph::categories(&prog, &g);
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
    let (results, cov) = nerva_interp::run_tests_cov(&prog, only.as_deref(), &c_sources, want_cov);
    let mut bad = results.iter().any(|r| r.status == "fail");
    if let (Some(c), Some(n)) = (&cov, min) {
        for (name, m) in [("functions", c.functions), ("branches", c.branches), ("statements", c.statements)] {
            if m.pct() < f64::from(n) {
                eprintln!("coverage: {name} {:.1}% is under {n}%", m.pct());
                bad = true;
            }
        }
    }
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
        if let Some(c) = &cov {
            // a filtered run (`--test`, `--affected`, `--category`, `--scope`) skips tests on purpose: its misses mean nothing
            if explicit {
                print_coverage(c, true);
            } else if only.is_none() {
                print_coverage(c, false);
            }
        }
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
    let result = match &cov {
        Some(c) => json!({ "tests": results, "coverage": c }),
        None => json!(results),
    };
    emit(json, diags, Some(result));
    bad as i32
}

const MAX_LISTED: usize = 50;
const MAX_LISTED_BRIEF: usize = 20;

/// `full` (asked for with `--coverage`, on stdout): one line per file and up to 50 misses. Otherwise a note on stderr, so the
/// summary stays the last line of stdout: the totals and up to 20 misses.
fn print_coverage(c: &Coverage, full: bool) {
    let m = |m: Metric| format!("{}/{} ({:.1}%)", m.hit, m.total, m.pct());
    let short = |m: Metric| format!("{}/{}", m.hit, m.total);
    let mut lines = vec![format!("coverage: functions {}, branches {}, statements {}", m(c.functions), m(c.branches), m(c.statements))];
    for f in c.files.iter().filter(|_| full) {
        lines.push(format!("  {}  functions {}, branches {}, statements {}", f.file, short(f.functions), short(f.branches), short(f.statements)));
    }
    let listed = if full { MAX_LISTED } else { MAX_LISTED_BRIEF };
    let misses: Vec<String> = c
        .files
        .iter()
        .flat_map(|f| f.uncovered.iter().map(move |u| match &u.name {
            Some(n) => {
                let bare: Vec<&str> = u.needs.iter().map(String::as_str).filter(|c| nerva_check::CAPS.contains(c) && !nerva_check::has_double(c)).collect();
                if bare.is_empty() { format!("{}:{} fn {n}", f.file, u.line) } else { format!("{}:{} fn {n} (needs {}, no test double)", f.file, u.line, bare.join(", ")) }
            }
            None => format!("{}:{}:{} {}", f.file, u.line, u.col, u.kind),
        }))
        .collect();
    if !misses.is_empty() {
        let more = misses.len().saturating_sub(listed);
        let tail = if more > 0 { format!(", ... and {more} more (all of them: `nerva test <path> --coverage`)") } else { String::new() };
        lines.push(format!("  uncovered: {}{tail}", misses.iter().take(listed).cloned().collect::<Vec<_>>().join(", ")));
    }
    for l in lines {
        if full { println!("{l}") } else { eprintln!("{l}") }
    }
}
