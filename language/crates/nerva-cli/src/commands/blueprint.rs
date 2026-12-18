//! `nerva blueprint explain <path> [--format=json] [--write]`, `prompt <path>`, `plugin add <point> <Class> [<path>]` and `plugin list [<path>]` (RFC-053).
use crate::blueprint::{manifest, plugins, prompt};
use std::collections::BTreeMap;
use std::path::Path;

const USAGE: &str = "usage: nerva blueprint explain <path> [--format=json] [--write] | nerva blueprint prompt <path> | nerva blueprint plugin add <point> <Class> [<path>] | nerva blueprint plugin list [<path>]";

pub(super) fn run(args: &[String]) -> i32 {
    let rest: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--")).collect();
    if rest.first().is_some_and(|s| s.as_str() == "plugin") {
        return plugin(&rest[1..]);
    }
    let (Some(sub), Some(path)) = (rest.first(), rest.get(1)) else {
        eprintln!("{USAGE}");
        return 2;
    };
    if !matches!(sub.as_str(), "explain" | "prompt") || rest.len() > 2 {
        eprintln!("{USAGE}");
        return 2;
    }
    let dir = Path::new(path.as_str());
    let facts = match manifest::collect(dir) {
        Ok(f) => f,
        Err(m) => {
            eprintln!("nerva blueprint: {m}");
            return 1;
        }
    };
    if sub.as_str() == "prompt" {
        print!("{}", prompt::render(&facts));
        return 0;
    }
    if args.iter().any(|a| a == "--write") {
        // the generated dispatchers first: they are part of what `BLUEPRINT.json` describes
        for (path, text) in &facts.stale {
            if let Err(e) = std::fs::write(dir.join(path), text) {
                eprintln!("nerva blueprint: cannot write {path}: {e}");
                return 1;
            }
            println!("wrote {}", dir.join(path).display());
        }
        let file = dir.join("BLUEPRINT.json");
        if let Err(e) = std::fs::write(&file, facts.file_text()) {
            eprintln!("nerva blueprint: cannot write {}: {e}", file.display());
            return 1;
        }
        println!("wrote {}", file.display());
    } else if args.iter().any(|a| a == "--format=json") {
        println!("{{\"schema_version\":1,\"diagnostics\":[],\"result\":{}}}", facts.json().render(false));
    } else {
        print!("{}", manifest::text(&facts));
    }
    0
}

/// The plugin points an app records and the classes it has switched on: `([blueprint.plugins], [project.plugins])`.
fn plugin_state(dir: &Path) -> Result<(Vec<plugins::PointDef>, BTreeMap<String, Vec<String>>), String> {
    let text = std::fs::read_to_string(dir.join("nerva.toml")).map_err(|_| format!("no nerva.toml in {}", dir.display()))?;
    let table = text.parse::<toml::Table>().map_err(|e| format!("nerva.toml is not valid TOML: {e}"))?;
    let defs = plugins::parse(table.get("blueprint").and_then(|b| b.get("plugins")))?;
    let active = table.get("project").and_then(|p| p.get("plugins")).and_then(|p| p.as_table()).map(|t| t.iter().map(|(k, v)| (k.clone(), v.as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).collect())).collect()).unwrap_or_default();
    Ok((defs, active))
}

/// `class` and the file (`infra/...`) of each class in `names`, found in the program.
pub(crate) fn class_files(p: &nerva_parser::Program, names: &[String]) -> Result<Vec<(String, String)>, String> {
    names.iter().map(|n| {
        let file = p.files.iter().filter(|f| !f.external && f.name.starts_with("infra/")).find(|f| f.items.iter().any(|i| matches!(i, nerva_parser::Item::Class(c) if &c.name == n && c.kind == nerva_parser::DeclKind::Class)));
        file.map(|f| (n.clone(), f.name.clone())).ok_or_else(|| format!("no plain `class {n}` in infra/: write it in {} with the functions of the plugin contract", plugins::class_file(n)))
    }).collect()
}

/// The `[project.plugins]` section of `nerva.toml` rewritten to `active`.
pub(crate) fn with_plugins(manifest: &str, active: &BTreeMap<String, Vec<String>>) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in manifest.lines() {
        if line.trim().starts_with('[') {
            skipping = line.trim() == "[project.plugins]";
        }
        if !skipping {
            out += line;
            out.push('\n');
        }
    }
    let body: String = active.iter().map(|(k, v)| format!("{k} = {}\n", toml::Value::Array(v.iter().map(|c| toml::Value::from(c.as_str())).collect()))).collect();
    if !body.is_empty() {
        out = format!("{}\n\n[project.plugins]\n{body}", out.trim_end());
    }
    out
}

fn plugin(rest: &[&String]) -> i32 {
    let fail = |m: String| {
        eprintln!("nerva blueprint plugin: {m}");
        1
    };
    match rest.first().map(|s| s.as_str()) {
        Some("list") if rest.len() <= 2 => {
            let dir = Path::new(rest.get(1).map(|s| s.as_str()).unwrap_or("."));
            let (defs, active) = match plugin_state(dir) {
                Ok(s) => s,
                Err(m) => return fail(m),
            };
            if defs.is_empty() {
                println!("no plugin points (this project was not made from a blueprint that has them)");
            }
            for d in defs {
                println!("{} ({}): {}", d.name, d.contract, active.get(&d.name).filter(|a| !a.is_empty()).map(|a| a.join(", ")).unwrap_or_else(|| "(none)".into()));
            }
            0
        }
        Some("add") if rest.len() == 3 || rest.len() == 4 => {
            let dir = Path::new(rest.get(3).map(|s| s.as_str()).unwrap_or("."));
            plugin_add(dir, rest[1], rest[2]).map_or_else(fail, |m| {
                println!("{m}");
                0
            })
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

fn plugin_add(dir: &Path, point: &str, class: &str) -> Result<String, String> {
    let (defs, mut active) = plugin_state(dir)?;
    let valid = defs.iter().map(|d| d.name.clone()).collect::<Vec<_>>().join(", ");
    let def = defs.into_iter().find(|d| d.name == point).ok_or_else(|| format!("no plugin point `{point}`; this project has: {}", if valid.is_empty() { "none".into() } else { valid }))?;
    if class.contains('.') {
        return Err(format!("`{class}` looks like a package: a plugin is a plain class in this project's infra/ (a package's class cannot be called from an infra, E0616); write `class <Name>` in {} and add that", plugins::class_file("<Name>")));
    }
    if active.get(point).is_some_and(|a| a.iter().any(|c| c == class)) {
        return Err(format!("`{class}` is already active for `{point}`"));
    }
    let (program, diags, _) = crate::load::load(dir);
    if let Some(d) = diags.iter().find(|d| d.is_error()) {
        return Err(format!("the project does not load ({}: {}); run `nerva check {}`", d.file, d.message, dir.display()));
    }
    let pt = plugins::point(&program, def)?;
    active.entry(point.to_string()).or_default().push(class.to_string());
    let classes = class_files(&program, &active[point])?;
    let text = plugins::render(&pt, &classes)?;
    // everything that is written, so a refused class leaves the project as it was
    let manifest_path = dir.join("nerva.toml");
    let old_manifest = std::fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?;
    let test_path = dir.join(plugins::conformance_path(class));
    let old = [(dir.join(&pt.file), std::fs::read_to_string(dir.join(&pt.file)).ok()), (test_path.clone(), std::fs::read_to_string(&test_path).ok())];
    let write = |p: &Path, t: &str| std::fs::create_dir_all(p.parent().unwrap_or(dir)).and_then(|_| std::fs::write(p, t)).map_err(|e| format!("cannot write {}: {e}", p.display()));
    let baseline = check(dir);
    write(&manifest_path, &with_plugins(&old_manifest, &active))?;
    write(&dir.join(&pt.file), &text)?;
    if old[1].1.is_none() {
        write(&test_path, &plugins::conformance(&pt.def, class))?;
    }
    if baseline.is_ok() {
        if let Err(m) = check(dir) {
            let _ = std::fs::write(&manifest_path, old_manifest);
            for (p, t) in old {
                let _ = match t {
                    Some(t) => std::fs::write(p, t),
                    None => std::fs::remove_file(p),
                };
            }
            return Err(format!("`{class}` does not fit the contract `{}`; nothing was changed. nerva check says:\n{m}", pt.def.contract));
        }
    }
    Ok(format!("added {class} to {point}: {} now routes to {}; the conformance test is {}; run `nerva test {}`{}", pt.file, active[point].join(", "), plugins::conformance_path(class), dir.display(), if baseline.is_err() { " (the project did not check before this change, so the class was not verified)" } else { "" }))
}

/// `nerva check --read-only <dir>` as a child process: Ok, or its diagnostics.
fn check(dir: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let o = std::process::Command::new(exe).args(["check", "--read-only"]).arg(dir).env("NERVA_TOOLCHAIN_ACTIVE", "1").output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}
