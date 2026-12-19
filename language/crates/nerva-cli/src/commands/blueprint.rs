//! `nerva blueprint explain <path> [--format=json] [--write]`, `prompt <path>`, `plugin add <name.point> <Class> [<path>]`, `plugin list [<path>]`, `slots [<path>]`, `add <ref> [<path>]`, `fill <name.slot> [<path>]` and `detach <name> [<path>]` (RFC-053, RFC-055).
use crate::blueprint::{manifest, plugins, prompt};
use std::collections::BTreeMap;
use std::path::Path;

const USAGE: &str = "usage: nerva blueprint explain <path> [--format=json] [--write] | nerva blueprint prompt <path> | nerva blueprint add <ref> [<path>] [--with=a,b] [--without=c] [--bind=Contract] [--registry=<name|url>] | nerva blueprint detach <name> [<path>] | nerva blueprint plugin add <name.point> <Class> [<path>] | nerva blueprint plugin list [<path>] | nerva blueprint slots [<path>] | nerva blueprint fill <name.slot> [<path>]";

pub(super) fn run(args: &[String]) -> i32 {
    let rest: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--")).collect();
    if rest.first().is_some_and(|s| s.as_str() == "plugin") {
        return plugin(&rest[1..]);
    }
    match rest.first().map(|s| s.as_str()) {
        Some("slots") if rest.len() <= 2 => return slots_status(Path::new(rest.get(1).map(|s| s.as_str()).unwrap_or("."))),
        Some("detach") if rest.len() == 2 || rest.len() == 3 => return detach(Path::new(rest.get(2).map(|s| s.as_str()).unwrap_or(".")), rest[1]),
        Some("add") if rest.len() == 2 || rest.len() == 3 => return add(Path::new(rest.get(2).map(|s| s.as_str()).unwrap_or(".")), rest[1], args),
        Some("fill") if rest.len() == 2 || rest.len() == 3 => return slot_add(Path::new(rest.get(2).map(|s| s.as_str()).unwrap_or(".")), rest[1]),
        _ => {}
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

/// The plugin points of the blueprints an app adopted (read from each blueprint's pinned `BLUEPRINT.json`, not from the app's
/// manifest) as (blueprint, point), and the classes the app has switched on per blueprint (`[plugins.<name>]`).
type Active = BTreeMap<String, BTreeMap<String, Vec<String>>>;

fn plugin_state(dir: &Path) -> Result<(Vec<(String, plugins::PointDef)>, Active), String> {
    let text = std::fs::read_to_string(dir.join("nerva.toml")).map_err(|_| format!("no nerva.toml in {}", dir.display()))?;
    let table = text.parse::<toml::Table>().map_err(|e| format!("nerva.toml is not valid TOML: {e}"))?;
    let mut defs = vec![];
    for (name, usage) in crate::project::blueprint_usages(dir) {
        for p in usage?["plugin_points"].as_array().into_iter().flatten() {
            let text = |k: &str| p[k].as_str().map(String::from);
            if let (Some(n), Some(c), Some(t)) = (text("name"), text("contract"), text("conformance_template")) {
                defs.push((name.clone(), plugins::PointDef { name: n, contract: c, template: t }));
            }
        }
    }
    let active = table.get("plugins").and_then(|p| p.as_table()).map(|t| t.iter().map(|(bp, points)| (bp.clone(), points.as_table().map(|t| t.iter().map(|(k, v)| (k.clone(), v.as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).collect())).collect()).unwrap_or_default())).collect()).unwrap_or_default();
    Ok((defs, active))
}

/// `class` and the file (`infra/...`) of each class in `names`, found in the program.
pub(crate) fn class_files(p: &nerva_parser::Program, names: &[String]) -> Result<Vec<(String, String)>, String> {
    names.iter().map(|n| {
        let file = p.files.iter().filter(|f| !f.external && f.name.starts_with("infra/")).find(|f| f.items.iter().any(|i| matches!(i, nerva_parser::Item::Class(c) if &c.name == n && c.kind == nerva_parser::DeclKind::Class)));
        file.map(|f| (n.clone(), f.name.clone())).ok_or_else(|| format!("no plain `class {n}` in infra/: write it in {} with the functions of the plugin contract", plugins::class_file(n)))
    }).collect()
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
                println!("no plugin points (this project did not adopt a blueprint that has them)");
            }
            for (bp, d) in defs {
                println!("{bp}.{} ({}): {}", d.name, d.contract, active.get(&bp).and_then(|a| a.get(&d.name)).filter(|a| !a.is_empty()).map(|a| a.join(", ")).unwrap_or_else(|| "(none)".into()));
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

fn plugin_add(dir: &Path, id: &str, class: &str) -> Result<String, String> {
    let (defs, mut all_active) = plugin_state(dir)?;
    let valid = defs.iter().map(|(b, d)| format!("{b}.{}", d.name)).collect::<Vec<_>>().join(", ");
    let (bp, point) = id.split_once('.').ok_or_else(|| format!("`{id}` needs the blueprint name: `<blueprint>.<point>`; this project has: {}", if valid.is_empty() { "none".into() } else { valid.clone() }))?;
    let (bp, point) = (bp.to_string(), point.to_string());
    let def = defs.into_iter().find(|(b, d)| *b == bp && d.name == point).map(|d| d.1).ok_or_else(|| format!("no plugin point `{id}`; this project has: {}", if valid.is_empty() { "none".into() } else { valid }))?;
    let mut active = all_active.remove(&bp).unwrap_or_default();
    let point = point.as_str();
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
    write(&manifest_path, &crate::blueprint::edit::with_plugins(&old_manifest, &bp, &active))?;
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

/// The class of `program` that says `fills <id>`: its file, line and name.
fn filler(program: &nerva_parser::Program, id: &str) -> Option<(String, u32, String)> {
    program.files.iter().filter(|f| !f.external).flat_map(|f| f.items.iter().map(move |i| (f, i))).find_map(|(f, i)| match i {
        nerva_parser::Item::Class(c) if c.fills.as_deref() == Some(id) => Some((f.name.clone(), c.pos.line, c.name.clone())),
        _ => None,
    })
}

fn slot_label(s: &nerva_check::Slot) -> (&'static str, &str) {
    match s {
        nerva_check::Slot::Contract { class, .. } => ("contract", class),
        nerva_check::Slot::Usecase { class, .. } => ("usecase", class),
        nerva_check::Slot::Class { class, .. } => ("class", class),
    }
}

/// The manifest text without blueprint `name`: its key in `[blueprints]` and `[features]` and its `[plugins.<name>]` table.
/// An emptied `[blueprints]` or `[features]` header goes too.
fn without_blueprint(text: &str, name: &str) -> String {
    let plugins = format!("[plugins.{name}]");
    let mut out: Vec<&str> = vec![];
    let mut table = "";
    for l in text.lines() {
        if l.trim().starts_with('[') {
            table = l.trim();
        }
        let key = l.split('=').next().map(str::trim);
        let own_key = matches!(table, "[blueprints]" | "[features]") && l.contains('=') && key == Some(name);
        if !(own_key || table == plugins) {
            out.push(l);
        }
    }
    let mut res: Vec<&str> = vec![];
    for (i, l) in out.iter().enumerate() {
        let empty = matches!(l.trim(), "[blueprints]" | "[features]") && out[i + 1..].iter().take_while(|n| !n.trim().starts_with('[')).all(|n| n.trim().is_empty());
        if !empty {
            res.push(l);
        }
    }
    let joined = res.join("\n");
    let mut t = joined;
    while t.contains("\n\n\n") {
        t = t.replace("\n\n\n", "\n\n");
    }
    format!("{}\n", t.trim_end())
}

/// `nerva blueprint add <ref> [<path>] [flags]`: adopts a blueprint into an existing app (the same routine as `new --from`).
fn add(dir: &Path, reference: &str, args: &[String]) -> i32 {
    match crate::blueprint::adopt::adopt(dir, reference, &crate::blueprint::adopt::Opts::flags(args)) {
        Ok(done) => {
            println!("adopted {} into {}", done.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(", "), dir.display());
            done.iter().for_each(|a| print!("{}", a.guide));
            println!("next: nerva check {}", dir.display());
            0
        }
        Err(crate::blueprint::adopt::Fail(code, m)) => {
            eprintln!("nerva blueprint add: {m}");
            code
        }
    }
}

/// `nerva blueprint detach <name> [<path>]`: the app stops being based on one blueprint. Its slots stop being checked, so this is
/// a step of its own: its `[blueprints]` key, its `[features]` and `[plugins.<name>]` entries, its `[[blueprint]]` block of
/// `nerva.lock` and `.nerva/blueprints/<name>/` go. The files it copied stay: they are the app's.
fn detach(dir: &Path, name: &str) -> i32 {
    let fail = |m: String| {
        eprintln!("nerva blueprint detach: {m}");
        1
    };
    let manifest = dir.join("nerva.toml");
    let Ok(text) = std::fs::read_to_string(&manifest) else { return fail(format!("no nerva.toml in {}", dir.display())) };
    let locks = crate::project::blueprint_locks(dir);
    let Some(lock) = locks.iter().find(|l| l.name == name) else {
        let have: Vec<String> = locks.iter().map(|l| l.name.clone()).collect();
        return fail(format!("{} has not adopted `{name}`{}", dir.display(), if have.is_empty() { String::new() } else { format!(" (it has: {})", have.join(", ")) }));
    };
    let rest: Vec<crate::project::BlueprintLock> = locks.iter().filter(|l| l.name != name).cloned().collect();
    let arch = dir.join("ARCHITECTURE.md");
    if let Ok(md) = std::fs::read_to_string(&arch) {
        let _ = std::fs::write(&arch, crate::blueprint::guidance::remove(&md, name));
    }
    let result = std::fs::write(&manifest, without_blueprint(&text, name)).map_err(|e| e.to_string()).and_then(|_| crate::project::set_blueprint_locks(dir, &rest));
    let _ = std::fs::remove_dir_all(dir.join(format!(".nerva/blueprints/{name}")));
    match result {
        Ok(()) => {
            println!("detached {} from {}: its slots are no longer checked", dir.display(), lock.id);
            0
        }
        Err(m) => fail(m),
    }
}

/// `nerva blueprint slots [<path>]`: each slot of every blueprint this app adopted, and the declaration that fills it.
fn slots_status(dir: &Path) -> i32 {
    let (slots, _) = crate::project::slots(dir);
    if slots.is_empty() {
        println!("no slots (this project did not adopt a blueprint that has them)");
        return 0;
    }
    let (program, _, _) = crate::load::load(dir);
    let mut open = 0;
    for s in &slots {
        let (kind, class) = slot_label(s);
        match filler(&program, &s.id()) {
            Some((file, line, name)) => println!("{} ({kind} {class}): filled by {name} at {file}:{line}", s.id()),
            None => {
                open += 1;
                println!("{} ({kind} {class}): not filled; `nerva blueprint fill {} {}` writes a skeleton", s.id(), s.id(), dir.display());
            }
        }
    }
    i32::from(open > 0)
}

/// A value of the type `ret` (the text after `->`) that a skeleton can return, when there is a plain one.
fn placeholder(ret: &str) -> Option<String> {
    let r: String = ret.split_whitespace().collect();
    Some(match r.as_str() {
        "" | "unit" => "()".into(),
        "text" => "\"\"".into(),
        "integer" => "0".into(),
        "bool" => "false".into(),
        _ if r.starts_with("Result<") && r.ends_with(",text>") => "Err(\"not implemented\")".into(),
        _ if r.starts_with("List<") => "[]".into(),
        _ if r.starts_with("Option<") => "None".into(),
        _ => return None,
    })
}

/// `fn <signature> { <placeholder> }` for each signature; Err names the first one with no plain placeholder.
fn skeleton_fns(sigs: &[String]) -> Result<String, String> {
    let mut out = String::new();
    for sig in sigs {
        let ret = sig.split_once("->").map_or("", |(_, r)| r);
        let body = placeholder(ret).ok_or_else(|| format!("`{sig}` returns a type with no plain placeholder: write it by hand"))?;
        out += &format!("  fn {sig} {{ {body} }}\n\n");
    }
    Ok(out.trim_end().to_string() + "\n")
}

/// `nerva blueprint fill <name.slot> [<path>]`: writes a skeleton for a slot nobody fills, with `fills` already in its header, then
/// formats and checks the project. The bodies are placeholders (`Err("not implemented")`): the logic is the app's to write.
fn slot_add(dir: &Path, id: &str) -> i32 {
    let fail = |m: String| {
        eprintln!("nerva blueprint fill: {m}");
        1
    };
    let (slots, _) = crate::project::slots(dir);
    let Some(slot) = slots.iter().find(|s| s.id() == id) else {
        return fail(format!("no slot `{id}`; this project has: {}", slots.iter().map(|s| s.id()).collect::<Vec<_>>().join(", ")));
    };
    let (program, diags, _) = crate::load::load(dir);
    if diags.iter().any(|d| d.is_error() && d.code != "E0622") {
        return fail(format!("the project does not load; run `nerva check {}`", dir.display()));
    }
    if let Some((file, line, name)) = filler(&program, id) {
        return fail(format!("slot `{id}` is already filled by {name} at {file}:{line}"));
    }
    let snake = nerva_check::snake_case(slot_label(slot).1);
    let (path, text) = match slot {
        nerva_check::Slot::Usecase { class, ops, .. } => match skeleton_fns(ops) {
            Ok(f) => (format!("usecase/{snake}.nrv"), format!("usecase {class} \"Fill in: what {class} does\" fills {id} {{\n{f}}}\n")),
            Err(m) => return fail(m),
        },
        nerva_check::Slot::Contract { contract, class, .. } => {
            let sigs: Vec<String> = program.files.iter().flat_map(|f| &f.items).find_map(|i| match i {
                nerva_parser::Item::Contract(c) if &c.name == contract => Some(c.ops.iter().map(|o| nerva_check::signature(&o.name, &o.params, &o.ret)).collect()),
                _ => None,
            }).unwrap_or_default();
            match skeleton_fns(&sigs) {
                Ok(f) => (format!("infra/{snake}.nrv"), format!("infra {class} satisfies {contract} fills {id} {{\n{f}}}\n")),
                Err(m) => return fail(m),
            }
        }
        nerva_check::Slot::Class { class, .. } => return fail(format!("slot `{id}` is the class {class} that the blueprint copied into the app: restore that file from the blueprint")),
    };
    let target = dir.join(&path);
    if target.exists() {
        return fail(format!("{path} exists already: add `fills {id}` to its header, or choose another name"));
    }
    if let Err(e) = std::fs::create_dir_all(target.parent().unwrap_or(dir)).and_then(|_| std::fs::write(&target, text)) {
        return fail(format!("cannot write {path}: {e}"));
    }
    println!("wrote {path}: a skeleton for slot `{id}` (placeholder bodies; write the logic and a test)");
    let exe = std::env::current_exe().ok();
    let checked = exe.and_then(|e| std::process::Command::new(e).arg("check").arg(dir).env("NERVA_TOOLCHAIN_ACTIVE", "1").output().ok());
    match checked {
        Some(o) if o.status.success() => 0,
        Some(o) => {
            eprint!("{}", String::from_utf8_lossy(&o.stderr));
            1
        }
        None => 0,
    }
}
