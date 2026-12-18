use super::fetch;
use crate::blueprint::{features, plugins};
use crate::registry::{parse_ref, semver::Req};
use std::path::Path;

/// The files of `nerva new <dir> --service`: the layered service of `nerva docs effects` ("Serving HTTP"), with tests and a `run.sh`.
const SERVICE: [(&str, &str); 9] = [
    ("domain/hit_store.nrv", include_str!("../../templates/service/domain/hit_store.nrv")),
    ("usecase/hit_api.nrv", include_str!("../../templates/service/usecase/hit_api.nrv")),
    ("infra/state_hit_store.nrv", include_str!("../../templates/service/infra/state_hit_store.nrv")),
    ("host/server.nrv", include_str!("../../templates/service/host/server.nrv")),
    ("composition/main.nrv", include_str!("../../templates/service/composition/main.nrv")),
    ("tests/usecase/hit_api.nrvt", include_str!("../../templates/service/tests/usecase/hit_api.nrvt")),
    ("tests/host/server.nrvt", include_str!("../../templates/service/tests/host/server.nrvt")),
    ("tests/infra/state_hit_store.nrvt", include_str!("../../templates/service/tests/infra/state_hit_store.nrvt")),
    ("run.sh", include_str!("../../templates/service/run.sh")),
];

pub(super) fn run(path: &str, service: bool) -> i32 {
    let dir = Path::new(path);
    if dir.exists() {
        eprintln!("{path} already exists; nerva new needs a path that does not exist yet (create files by hand in an existing folder)");
        return 2;
    }
    let layers = ["domain", "usecase", "infra", "host", "composition", "tests"];
    for l in layers {
        std::fs::create_dir_all(dir.join(l)).unwrap();
    }
    if service {
        for (file, text) in SERVICE {
            let target = dir.join(file);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, text).unwrap();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        println!("created {path}, a layered HTTP service with tests; try: nerva test {path} && PORT=8080 {path}/run.sh");
        return 0;
    }
    std::fs::write(dir.join("composition/main.nrv"), "class Main {\n  fn main() -> unit needs Console { print(\"hello\") }\n}\n").unwrap();
    println!("created {path}; try: nerva run {path}");
    0
}

/// `nerva new <dir> --from <owner.name>[@req] [--registry=<name|url>] [--with=a,b] [--without=c]` (RFC-053): a project made from a published blueprint.
/// The new project is ordinary source; it records `[project] blueprint` and the slots it still has to fill, and nothing else ties it to the blueprint.
pub(super) fn run_from(path: &str, reference: &str, args: &[String]) -> i32 {
    let dir = Path::new(path);
    if dir.exists() {
        eprintln!("{path} already exists; nerva new needs a path that does not exist yet");
        return 2;
    }
    if args.iter().any(|a| a == "--service") {
        eprintln!("nerva new: --service and --from cannot be used together");
        return 2;
    }
    let (key, req) = match parse_ref(reference) {
        Some((o, n, r)) => (format!("{o}.{n}"), r),
        None if reference.contains('.') && !reference.contains('@') => (reference.to_string(), "*".to_string()),
        None => {
            eprintln!("nerva new: --from takes owner.name or owner.name@requirement, not `{reference}`");
            return 2;
        }
    };
    let fail = |m: String| {
        eprintln!("nerva new: {m}");
        1
    };
    let req = match Req::parse(&req) {
        Ok(r) => r,
        Err(m) => return fail(m),
    };
    let (version, files) = match fetch::download_matching(args, &key, &req) {
        Ok(f) => f,
        Err(m) => return fail(m),
    };
    let file = |name: &str| files.iter().find(|f| f.0 == name).map(|f| f.1.as_str());
    let manifest = file("nerva.toml").and_then(|t| t.parse::<toml::Table>().ok());
    let is_blueprint = manifest.as_ref().and_then(|m| m.get("project")?.get("type")?.as_str()) == Some("blueprint");
    let usage: Option<serde_json::Value> = file("BLUEPRINT.json").and_then(|t| serde_json::from_str(t).ok());
    let (Some(manifest), Some(usage), true) = (manifest, usage, is_blueprint) else {
        return fail(format!("{key}@{version} is not a blueprint (it has no [project] type = \"blueprint\" and BLUEPRINT.json)"));
    };
    let starter: Vec<&str> = manifest.get("blueprint").and_then(|b| b.get("starter")).and_then(|s| s.as_array()).into_iter().flatten().filter_map(|s| s.as_str()).collect();
    // features: the defaults, plus --with, minus --without; what a feature left out is not copied, not bound, not depended on
    let all = match features::parse(manifest.get("blueprint").and_then(|b| b.get("features"))) {
        Ok(f) => f,
        Err(m) => return fail(m),
    };
    let value = |flag: &str| args.iter().find_map(|a| a.strip_prefix(flag)).map(String::from);
    let chosen = match features::choose(&all, &features::list(value("--with=").as_deref()), &features::list(value("--without=").as_deref())) {
        Ok(c) => c,
        Err(m) => {
            eprintln!("nerva new: {m}");
            return 2;
        }
    };
    let off: Vec<&features::Feature> = all.iter().filter(|f| !chosen.contains(&f.name)).collect();
    let on: Vec<&features::Feature> = all.iter().filter(|f| chosen.contains(&f.name)).collect();
    let left_out = |f: &str| off.iter().any(|x| x.files.iter().any(|y| y == f)) && !on.iter().any(|x| x.files.iter().any(|y| y == f));
    for (p, c) in files.iter().filter(|f| f.0 != "nerva.toml" && !starter.contains(&f.0.as_str()) && !left_out(&f.0)) {
        let c = if p.starts_with("composition/") && p.ends_with(".nrv") { features::filter(c, &off) } else { c.clone() };
        let target = dir.join(p);
        if let Err(e) = std::fs::create_dir_all(target.parent().unwrap_or(dir)).and_then(|_| std::fs::write(&target, c)) {
            return fail(format!("cannot write {}: {e}", target.display()));
        }
    }
    let mut app = app_manifest(&manifest, &usage, &format!("{key}@{version}"), (!all.is_empty()).then_some(&chosen[..]), &on, &off);
    let has_deps = app.contains("[dependencies]");
    let write = ["domain", "usecase"].iter().try_for_each(|l| std::fs::create_dir_all(dir.join(l))).and_then(|_| std::fs::write(dir.join("nerva.toml"), &app));
    if let Err(e) = write {
        return fail(format!("cannot write {path}/nerva.toml: {e}"));
    }
    println!("created {path} from {key}@{version}");
    if has_deps {
        if let Err(m) = fetch::fetch_into(args, dir) {
            return fail(format!("the project was written, but its dependencies were not fetched: {m}; run `nerva fetch {path}`"));
        }
    }
    let active = match plugin_files(dir, &manifest, &on) {
        Ok(a) => a,
        Err(m) => return fail(format!("the project was written, but its plugin points were not set up: {m}")),
    };
    if !active.is_empty() {
        app = super::blueprint::with_plugins(&app, &active);
        if let Err(e) = std::fs::write(dir.join("nerva.toml"), &app) {
            return fail(format!("cannot write {path}/nerva.toml: {e}"));
        }
    }
    print!("{}", guide(dir, path, &usage, &all, &chosen, &active));
    0
}

/// The new project's `nerva.toml`: an app that records its blueprint and the slots it must fill, with the blueprint's parts and registries.
fn app_manifest(blueprint: &toml::Table, usage: &serde_json::Value, from: &str, chosen: Option<&[String]>, on: &[&features::Feature], off: &[&features::Feature]) -> String {
    let mut out = String::from("[project]\ntype = \"app\"\n");
    if let Some(n) = blueprint.get("project").and_then(|p| p.get("nerva")).and_then(|n| n.as_str()) {
        out += &format!("nerva = {}\n", toml::Value::from(n));
    }
    out += &format!("blueprint = {}\n", toml::Value::from(from));
    if let Some(c) = chosen {
        out += &format!("features = {}\n", toml::Value::Array(c.iter().map(|n| toml::Value::from(n.as_str())).collect()));
    }
    // the slots as the app's checker needs them: the signatures come from BLUEPRINT.json, which `publish` checked against the code
    let slots: Vec<String> = usage["slots"].as_array().into_iter().flatten().filter_map(|s| {
        let text = |k: &str| toml::Value::from(s[k].as_str().unwrap_or(""));
        Some(if s["kind"] == "usecase" {
            let ops: Vec<toml::Value> = s["operations"].as_array()?.iter().filter_map(|o| o["signature"].as_str().map(toml::Value::from)).collect();
            format!("  {{ usecase = {}, ops = {} }},\n", text("class"), toml::Value::Array(ops))
        } else {
            format!("  {{ contract = {}, class = {} }},\n", text("contract"), text("class"))
        })
    }).collect();
    if !slots.is_empty() {
        out += &format!("\n[blueprint]\nslots = [\n{}]\n", slots.concat());
    }
    // the plugin points: what `nerva blueprint plugin add` needs later (the contract and the conformance test template)
    if let Some(p) = blueprint.get("blueprint").and_then(|b| b.get("plugins")) {
        let mut inner = toml::Table::new();
        inner.insert("plugins".into(), p.clone());
        let mut outer = toml::Table::new();
        outer.insert("blueprint".into(), toml::Value::Table(inner));
        out += &format!("\n{}", toml::to_string(&outer).unwrap_or_default());
    }
    // the parts and registries the blueprint names, as they are written there; a part only a feature that is off needs is left out
    let mut rest = toml::Table::new();
    for k in ["default-registry", "registries", "dependencies"] {
        if let Some(v) = blueprint.get(k) {
            rest.insert(k.into(), v.clone());
        }
    }
    if let Some(d) = rest.get_mut("dependencies").and_then(|d| d.as_table_mut()) {
        let used: Vec<&str> = on.iter().flat_map(|f| f.dependencies.iter().map(|s| s.as_str())).collect();
        let left_out: Vec<&str> = off.iter().flat_map(|f| f.dependencies.iter().map(|s| s.as_str())).collect();
        d.retain(|k, _| used.contains(&&k[..]) || !left_out.contains(&&k[..]));
    }
    if rest.get("dependencies").and_then(|d| d.as_table()).is_some_and(|d| d.is_empty()) {
        rest.remove("dependencies");
    }
    if !rest.is_empty() {
        out += &format!("\n{}", toml::to_string(&rest).unwrap_or_default());
    }
    out
}

/// What an agent needs after `new --from`: the slots to write, the files to read, the next command.
fn guide(dir: &Path, path: &str, usage: &serde_json::Value, all: &[features::Feature], chosen: &[String], active: &std::collections::BTreeMap<String, Vec<String>>) -> String {
    let mut out = String::new();
    if !all.is_empty() {
        out += &format!("features: {}\n", all.iter().map(|f| format!("{} ({})", f.name, if chosen.contains(&f.name) { "on" } else { "off" })).collect::<Vec<_>>().join(", "));
    }
    for p in usage["plugin_points"].as_array().into_iter().flatten() {
        let name = p["name"].as_str().unwrap_or("");
        out += &format!("plugin point {name} ({}): {}; add more with `nerva blueprint plugin add {name} <Class> {path}`\n", p["contract"].as_str().unwrap_or(""), active.get(name).map(|a| a.join(", ")).unwrap_or_else(|| "none yet".into()));
    }
    let slots = usage["slots"].as_array().cloned().unwrap_or_default();
    if !slots.is_empty() {
        out += "slots to write (nerva check reports E0622 until they exist):\n";
    }
    for s in &slots {
        out += &format!("  {} {} in {}\n", s["kind"].as_str().unwrap_or(""), s["class"].as_str().unwrap_or(""), s["write_to"].as_str().unwrap_or(""));
        for o in s["operations"].as_array().into_iter().flatten() {
            out += &format!("    {}\n", o["signature"].as_str().unwrap_or(""));
        }
    }
    let first: Vec<&str> = usage["read_first"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).filter(|f| dir.join(f).is_file()).collect();
    out += "read first (BLUEPRINT.json has the full facts):\n";
    for (i, f) in first.iter().enumerate() {
        out += &format!("  {}. {f}\n", i + 1);
    }
    let headings: Vec<&str> = usage["architecture"]["headings"].as_array().into_iter().flatten().filter_map(|h| h.as_str()).collect();
    out += &format!("ARCHITECTURE.md sections: {}\n", headings.join(", "));
    out += &format!("next: nerva check {path}\n");
    out
}

/// Writes the dispatcher of every plugin point for the plugin classes the chosen features add, and their conformance tests.
/// Returns what is active per point, for `[project.plugins]`.
fn plugin_files(dir: &Path, blueprint: &toml::Table, on: &[&features::Feature]) -> Result<std::collections::BTreeMap<String, Vec<String>>, String> {
    let defs = plugins::parse(blueprint.get("blueprint").and_then(|b| b.get("plugins")))?;
    let mut active = std::collections::BTreeMap::new();
    if defs.is_empty() {
        return Ok(active);
    }
    let (program, diags, _) = crate::load::load(dir);
    if let Some(d) = diags.iter().find(|d| d.is_error()) {
        return Err(format!("{}: {}", d.file, d.message));
    }
    for def in defs {
        let name = def.name.clone();
        let pt = plugins::point(&program, def)?;
        let classes: Vec<(String, String)> = on.iter().flat_map(|f| f.files.iter().flat_map(|file| plugins::classes_in(&program, &pt, file).into_iter().map(move |c| (c, file.clone())))).collect();
        let write = |p: std::path::PathBuf, t: String| std::fs::create_dir_all(p.parent().unwrap_or(dir)).and_then(|_| std::fs::write(&p, t)).map_err(|e| format!("cannot write {}: {e}", p.display()));
        write(dir.join(&pt.file), plugins::render(&pt, &classes)?)?;
        for (c, _) in &classes {
            write(dir.join(plugins::conformance_path(c)), plugins::conformance(&pt.def, c))?;
        }
        if !classes.is_empty() {
            active.insert(name, classes.into_iter().map(|c| c.0).collect());
        }
    }
    Ok(active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dependency_only_a_feature_that_is_off_needs_is_not_written() {
        let bp: toml::Table = "[dependencies]\na = \"o.a@1\"\nb = \"o.b@1\"\n\n[blueprint.features]\nf = { dependencies = [\"b\"] }\n".parse().unwrap();
        let all = features::parse(bp.get("blueprint").and_then(|b| b.get("features"))).unwrap();
        let usage = serde_json::json!({"slots": []});
        let off = app_manifest(&bp, &usage, "o.s@1.0.0", Some(&[]), &[], &[&all[0]]);
        assert!(off.contains("a = ") && !off.contains("b = "), "{off}");
        let on = app_manifest(&bp, &usage, "o.s@1.0.0", Some(&["f".to_string()]), &[&all[0]], &[]);
        assert!(on.contains("a = ") && on.contains("b = ") && on.contains("features = [\"f\"]"), "{on}");
    }
}
