//! Adopting a blueprint into an app (RFC-055): `nerva new <dir> --from <ref> [--from <ref> ...]` and `nerva blueprint add <ref>`
//! run this one routine. A blueprint is copied once (files that do not exist yet), its composition lines are merged into the app's
//! one composition, its guidance into `ARCHITECTURE.md`, and the app records it in `[blueprints]` and `nerva.lock`. Anything
//! that fails after the first write is undone (the journal), so an `add` leaves the app as it was or adopted.
use super::{compose, edit, features, guidance, manifest::is_scaffolded, plugins};
use crate::commands::{download_matching, fetch_into, read_pkg};
use crate::project::{self, BlueprintLock};
use crate::registry::{parse_ref, semver::Req};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A failure and the exit code it gives: 2 for a usage error, 1 otherwise.
pub struct Fail(pub i32, pub String);

impl From<String> for Fail {
    fn from(m: String) -> Fail {
        Fail(1, m)
    }
}

fn usage_err(m: impl Into<String>) -> Fail {
    Fail(2, m.into())
}

fn fail(m: impl Into<String>) -> Fail {
    Fail(1, m.into())
}

/// What one `--from` / `add` asks for. `args` are all the command's arguments (the registry flags are read from them).
#[derive(Default, Clone)]
pub struct Opts {
    pub args: Vec<String>,
    pub with: Vec<String>,
    pub without: Vec<String>,
    pub binds: Vec<String>,
}

impl Opts {
    /// The `--with=`, `--without=` and `--bind=` flags of `args`.
    pub fn flags(args: &[String]) -> Opts {
        let value = |flag: &str| args.iter().filter_map(|a| a.strip_prefix(flag)).flat_map(|v| features::list(Some(v))).collect::<Vec<_>>();
        Opts { args: args.to_vec(), with: value("--with="), without: value("--without="), binds: value("--bind=") }
    }
}

pub struct Adopted {
    pub id: String,
    pub guide: String,
}

/// Files written and directories created, so a failure can put the app back.
#[derive(Default)]
struct Journal {
    files: Vec<(PathBuf, Option<String>)>,
    dirs: Vec<PathBuf>,
}

impl Journal {
    fn save(&mut self, p: &Path) {
        if !self.files.iter().any(|f| f.0 == p) {
            self.files.push((p.to_path_buf(), std::fs::read_to_string(p).ok()));
        }
    }

    fn write(&mut self, p: &Path, text: &str) -> Result<(), String> {
        self.save(p);
        if let Some(parent) = p.parent() {
            let (mut missing, mut cur) = (None, parent);
            while !cur.as_os_str().is_empty() && !cur.exists() {
                missing = Some(cur.to_path_buf());
                cur = cur.parent().unwrap_or(Path::new(""));
            }
            self.dirs.extend(missing);
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        std::fs::write(p, text).map_err(|e| format!("cannot write {}: {e}", p.display()))
    }

    fn undo(&mut self) {
        for (p, old) in self.files.drain(..).rev() {
            let _ = match old {
                Some(t) => std::fs::write(&p, t),
                None => std::fs::remove_file(&p),
            };
        }
        for d in self.dirs.drain(..).rev() {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

/// A registry web URL (`http://host/<owner>/blueprints/<name>[@req]`, or without `blueprints/`) as `owner.name[@req]`,
/// with its origin as `--registry=` unless one is given. Anything else passes through.
pub fn from_url(reference: &str, args: &[String]) -> Result<(String, Vec<String>), String> {
    let Some((scheme, rest)) = reference.split_once("://") else { return Ok((reference.into(), args.to_vec())) };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    let (owner, name) = match parts.as_slice() {
        [o, "blueprints", n] | [o, n] if !o.is_empty() && *n != "blueprints" => (*o, *n),
        _ => return Err(format!("a blueprint URL needs the package: {scheme}://{host}/<owner>/blueprints/<name>")),
    };
    let mut args = args.to_vec();
    if !args.iter().any(|a| a.starts_with("--registry=")) {
        args.push(format!("--registry={scheme}://{host}"));
    }
    Ok((format!("{owner}.{name}"), args))
}

/// `to` as a path relative to the folder `from` (both absolute): `../../packages/x`.
pub fn relative_to(from: &Path, to: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out: Vec<String> = vec!["..".into(); a.len() - common];
    out.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    out.join("/")
}

struct Source {
    key: String,
    version: String,
    files: Vec<(String, String)>,
    folder: Option<PathBuf>,
}

/// A blueprint in a folder is read like `nerva package` would, with no publish step; otherwise it comes from the registry.
/// An `includes` entry is looked up first as a sibling folder of the including blueprint (`../<name>`).
fn resolve(reference: &str, args: &[String], sibling_of: Option<&Path>) -> Result<Source, Fail> {
    let sibling = sibling_of.zip(parse_ref(reference)).and_then(|(d, (o, n, _))| {
        let s = d.parent()?.join(&n);
        (s.join("nerva.toml").is_file() && read_pkg(&s).is_ok_and(|p| p.owner.as_deref().unwrap_or("local") == o && p.name == n)).then_some(s)
    });
    let folder = sibling.or_else(|| (reference.starts_with('.') || reference.starts_with('/') || Path::new(reference).join("nerva.toml").is_file()).then(|| PathBuf::from(reference)));
    if let Some(d) = folder {
        return match read_pkg(&d) {
            Ok(p) if p.kind == "blueprint" => Ok(Source { key: format!("{}.{}", p.owner.as_deref().unwrap_or("local"), p.name), version: p.version, files: p.files, folder: Some(d) }),
            Ok(p) => Err(fail(format!("{} is not a blueprint (it is a {})", d.display(), p.kind))),
            Err(m) => Err(fail(format!("{}: {m}", d.display()))),
        };
    }
    let (key, req) = match parse_ref(reference) {
        Some((o, n, r)) => (format!("{o}.{n}"), r),
        None if reference.contains('.') && !reference.contains('@') => (reference.to_string(), "*".to_string()),
        None => return Err(usage_err(format!("--from takes owner.name, owner.name@requirement, a registry URL or a folder, not `{reference}`"))),
    };
    let req = Req::parse(&req)?;
    let (version, files) = download_matching(args, &key, &req)?;
    Ok(Source { key, version, files, folder: None })
}

/// Adopts `reference` (and what it `includes`) into the app in `dir`. Returns what was adopted, with the guide to print.
pub fn adopt(dir: &Path, reference: &str, opts: &Opts) -> Result<Vec<Adopted>, Fail> {
    let (reference, args) = from_url(reference, &opts.args).map_err(usage_err)?;
    let opts = Opts { args, ..opts.clone() };
    let (mut journal, mut out) = (Journal::default(), vec![]);
    let result = one(&mut journal, dir, &reference, &opts, None, &mut vec![], &mut out);
    if result.is_err() {
        journal.undo();
    }
    result.map(|_| out)
}

fn quote(s: &str) -> String {
    toml::Value::from(s).to_string()
}

#[allow(clippy::too_many_arguments)]
fn one(j: &mut Journal, dir: &Path, reference: &str, opts: &Opts, parent: Option<&Path>, stack: &mut Vec<String>, out: &mut Vec<Adopted>) -> Result<(), Fail> {
    let Source { key, version, files, folder } = resolve(reference, &opts.args, parent)?;
    let (id, name) = (format!("{key}@{version}"), project::id_name(&key).to_string());
    if stack.contains(&key) {
        return Err(fail(format!("include cycle: {} -> {key}; nothing was written", stack.join(" -> "))));
    }
    let manifest_path = dir.join("nerva.toml");
    let app_text = std::fs::read_to_string(&manifest_path).map_err(|_| fail(format!("no nerva.toml in {}: a blueprint is adopted into an app", dir.display())))?;
    app_text.parse::<toml::Table>().map_err(|e| fail(format!("nerva.toml is not valid TOML: {e}")))?;
    if project::project_type(dir)? != project::ProjectType::App {
        return Err(fail(format!("{} is not an app: only an app adopts blueprints", dir.display())));
    }
    if project::adopted(dir).iter().any(|a| a.0 == name) {
        return Err(fail(format!("{name} is already adopted: an app adopts a blueprint once")));
    }
    let file = |n: &str| files.iter().find(|f| f.0 == n).map(|f| f.1.as_str());
    let manifest = file("nerva.toml").and_then(|t| t.parse::<toml::Table>().ok());
    let is_blueprint = manifest.as_ref().and_then(|m| m.get("project")?.get("type")?.as_str()) == Some("blueprint");
    let usage: Option<serde_json::Value> = file("BLUEPRINT.json").and_then(|t| serde_json::from_str(t).ok());
    let (Some(mut manifest), Some(usage), true) = (manifest, usage, is_blueprint) else {
        return Err(fail(format!("{id} is not a blueprint (it has no [project] type = \"blueprint\" and BLUEPRINT.json)")));
    };
    if usage["schema_version"] != 2 {
        return Err(fail(format!("the BLUEPRINT.json of {id} is not schema 2: ask its author to run `nerva blueprint explain <folder> --write` with a current nerva")));
    }
    // what it includes is adopted first, each as its own entry
    stack.push(key.clone());
    for inc in usage["includes"].as_array().into_iter().flatten().filter_map(|i| i.as_str()) {
        let (_, n, req) = parse_ref(inc).ok_or_else(|| fail(format!("{id} includes `{inc}`, which is not owner.name@requirement")))?;
        if let Some((_, have)) = project::adopted(dir).into_iter().find(|a| a.0 == n) {
            let ok = have.split_once('@').and_then(|(_, v)| crate::registry::semver::Version::parse(v).ok()).is_some_and(|v| Req::parse(&req).is_ok_and(|r| r.matches(&v)));
            if ok {
                continue;
            }
            return Err(fail(format!("{id} includes {inc}, but the app has {have}")));
        }
        one(j, dir, inc, &Opts { args: opts.args.clone(), ..Default::default() }, folder.as_deref(), stack, out)?;
    }
    stack.pop();
    // the included blueprints changed the manifest: work from what is on disk now
    let app_text = std::fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?;
    let app_table = app_text.parse::<toml::Table>().map_err(|e| fail(format!("nerva.toml is not valid TOML: {e}")))?;
    let app_abs = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    // parts in other folders (`[packages]`) are written relative to the app, so the pair can move together
    if let (Some(d), Some(pk)) = (&folder, manifest.get_mut("packages").and_then(|p| p.as_table_mut())) {
        for (part, v) in pk.iter_mut() {
            let rel = v.as_str().unwrap_or("").to_string();
            match d.join(&rel).canonicalize() {
                Ok(abs) => *v = toml::Value::String(relative_to(&app_abs, &abs)),
                Err(_) => return Err(fail(format!("part `{part}` points at {rel}, which does not exist next to {}", d.display()))),
            }
        }
    }
    let bp = manifest.get("blueprint");
    let starters: Vec<String> = bp.and_then(|b| b.get("starter")).and_then(|s| s.as_array()).into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect();
    // features: the defaults, plus --with, minus --without; what a feature left out is not copied, not bound, not depended on
    let all = features::parse(bp.and_then(|b| b.get("features")))?;
    let chosen = features::choose(&all, &opts.with, &opts.without).map_err(usage_err)?;
    let off: Vec<&features::Feature> = all.iter().filter(|f| !chosen.contains(&f.name)).collect();
    let on: Vec<&features::Feature> = all.iter().filter(|f| chosen.contains(&f.name)).collect();
    let left_out = |f: &str| off.iter().any(|x| x.files.iter().any(|y| y == f)) && !on.iter().any(|x| x.files.iter().any(|y| y == f));

    // the files: refused as a whole when one exists, so the app is never half written
    let to_write: Vec<&(String, String)> = files.iter().filter(|f| is_scaffolded(&f.0, &starters) && !left_out(&f.0)).collect();
    let others = project::blueprint_usages(dir);
    let clash: Vec<String> = to_write.iter().filter(|f| dir.join(&f.0).exists()).map(|f| {
        let owner = others.iter().find(|(_, u)| u.as_ref().is_ok_and(|u| u["owns"]["paths"].as_array().into_iter().flatten().any(|p| p == f.0.as_str()))).map(|o| format!(" (owned by {})", o.0));
        format!("{}{}", f.0, owner.unwrap_or_default())
    }).collect();
    if !clash.is_empty() {
        return Err(fail(format!("{name} would overwrite {}; nothing was written (a blueprint never replaces a file: rename or move yours)", clash.join(", "))));
    }

    // the composition: its import, bind and start lines go into the app's one composition
    let comp_dir = dir.join("composition");
    let own_nrv: Vec<PathBuf> = std::fs::read_dir(&comp_dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "nrv")).collect();
    let comp_path = if comp_dir.join("main.nrv").is_file() { comp_dir.join("main.nrv") } else if own_nrv.len() == 1 { own_nrv[0].clone() } else { comp_dir.join("main.nrv") };
    let bp_comps: Vec<String> = files.iter().filter(|f| f.0.starts_with("composition/") && f.0.ends_with(".nrv")).map(|f| features::filter(&f.1, &off)).collect();
    let provided: Vec<(String, String)> = bp_comps.iter().flat_map(|t| compose::binds(t)).collect();
    if let Some(c) = opts.binds.iter().find(|c| !provided.iter().any(|p| &p.0 == *c)) {
        return Err(usage_err(format!("--bind={c}: {name} provides no `{c}`")));
    }
    let mut comp = std::fs::read_to_string(&comp_path).ok();
    for t in &bp_comps {
        comp = Some(compose::merge(comp.as_deref(), t, &opts.binds).map_err(|m| fail(format!("{name}: {m}; nothing was written")))?);
    }

    // nerva.toml: the blueprint's parts and registries (as written there), and what the app records about it
    let mut text = app_text.clone();
    let project_has = |k: &str| app_table.get("project").and_then(|p| p.get(k)).is_some();
    if let (Some(n), false) = (manifest.get("project").and_then(|p| p.get("nerva")), project_has("nerva")) {
        text = edit::set_key(&text, "project", "nerva", &edit::inline(n));
    }
    if let (Some(r), None) = (manifest.get("default-registry"), app_table.get("default-registry")) {
        text = edit::set_key(&text, "", "default-registry", &edit::inline(r));
    }
    let used: Vec<&str> = on.iter().flat_map(|f| f.dependencies.iter().map(|s| s.as_str())).collect();
    let dropped: Vec<&str> = off.iter().flat_map(|f| f.dependencies.iter().map(|s| s.as_str())).collect();
    let mut has_deps = false;
    for table in ["registries", "dependencies", "packages"] {
        for (k, v) in manifest.get(table).and_then(|t| t.as_table()).into_iter().flatten() {
            if table == "dependencies" {
                if dropped.contains(&k.as_str()) && !used.contains(&k.as_str()) {
                    continue;
                }
                has_deps = true;
            }
            match app_table.get(table).and_then(|t| t.get(k)) {
                Some(old) if old == v => {}
                Some(old) => return Err(fail(format!("{name} wants [{table}] {k} = {} but the app has {}; nothing was written (rename one of them)", edit::inline(v), edit::inline(old)))),
                None => text = edit::set_key(&text, table, k, &edit::inline(v)),
            }
        }
    }
    text = edit::set_key(&text, "blueprints", &name, &quote(&id));
    if !all.is_empty() {
        text = edit::set_key(&text, "features", &name, &edit::inline(&toml::Value::Array(chosen.iter().map(|c| toml::Value::from(c.as_str())).collect())));
    }
    for c in &opts.binds {
        text = edit::set_key(&text, "bind", c, &quote(&name));
    }

    let usage_text = file("BLUEPRINT.json").unwrap_or_default();
    let source = folder.as_ref().map(|d| relative_to(&app_abs, &d.canonicalize().unwrap_or_else(|_| d.to_path_buf()))).unwrap_or_default();
    let mut locks = project::blueprint_locks(dir);
    locks.push(BlueprintLock { name: name.clone(), id: id.clone(), sha256: project::sha(usage_text), source });

    // everything is checked: write it
    for (p, c) in &to_write {
        j.write(&dir.join(p), c)?;
    }
    if let Some(c) = &comp {
        j.write(&comp_path, c)?;
    }
    j.write(&manifest_path, &text)?;
    let arch = dir.join("ARCHITECTURE.md");
    j.write(&arch, &guidance::upsert(std::fs::read_to_string(&arch).ok().as_deref(), &name, &version, &usage))?;
    j.write(&dir.join(format!(".nerva/blueprints/{name}/BLUEPRINT.json")), usage_text)?;
    j.save(&dir.join("nerva.lock"));
    project::set_blueprint_locks(dir, &locks)?;
    if has_deps {
        fetch_into(&opts.args, dir).map_err(|m| fail(format!("the dependencies of {id} were not fetched: {m}; nothing was kept (run again, or `nerva fetch`)")))?;
    }
    let active = plugin_files(j, dir, &manifest, &on)?;
    if !active.is_empty() {
        let now = std::fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?;
        j.write(&manifest_path, &edit::with_plugins(&now, &name, &active))?;
    }
    out.push(Adopted { guide: guide(dir, &name, &usage, &all, &chosen, &active), id });
    Ok(())
}

/// What an agent needs after adopting: the slots to write, the files to read, the next command.
fn guide(dir: &Path, name: &str, usage: &serde_json::Value, all: &[features::Feature], chosen: &[String], active: &BTreeMap<String, Vec<String>>) -> String {
    let path = dir.display();
    let mut out = format!("{name}:\n");
    if !all.is_empty() {
        out += &format!("  features: {}\n", all.iter().map(|f| format!("{} ({})", f.name, if chosen.contains(&f.name) { "on" } else { "off" })).collect::<Vec<_>>().join(", "));
    }
    for p in usage["plugin_points"].as_array().into_iter().flatten() {
        let point = p["name"].as_str().unwrap_or("");
        out += &format!("  plugin point {name}.{point} ({}): {}; add more with `nerva blueprint plugin add {name}.{point} <Class> {path}`\n", p["contract"].as_str().unwrap_or(""), active.get(point).map(|a| a.join(", ")).unwrap_or_else(|| "none yet".into()));
    }
    let settings: Vec<&str> = usage["settings"].as_array().into_iter().flatten().filter_map(|s| s["name"].as_str()).collect();
    if !settings.is_empty() {
        out += &format!("  settings it reads (add them to the host's schema()): {}\n", settings.join(", "));
    }
    let slots = usage["slots"].as_array().cloned().unwrap_or_default();
    if !slots.is_empty() {
        out += "  slots to write (nerva check reports E0622 until they exist; `nerva blueprint fill <id> <path>` writes a skeleton):\n";
    }
    for s in &slots {
        out += &format!("    {} ({} {}) in {}\n", s["id"].as_str().unwrap_or(""), s["kind"].as_str().unwrap_or(""), s["class"].as_str().unwrap_or(""), s["write_to"].as_str().unwrap_or(""));
        for o in s["operations"].as_array().into_iter().flatten() {
            out += &format!("      {}\n", o["signature"].as_str().unwrap_or(""));
        }
    }
    out += "  the files the blueprint copied are yours now: edit them freely\n";
    let first: Vec<&str> = usage["read_first"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).filter(|f| dir.join(f).is_file()).collect();
    out += "  read first (in this app; ARCHITECTURE.md has the blueprint's guidance):\n";
    for (i, f) in first.iter().enumerate() {
        out += &format!("    {}. {f}\n", i + 1);
    }
    out
}

/// Writes the dispatcher of every plugin point for the plugin classes the chosen features add, and their conformance tests.
/// Returns what is active per point, for `[plugins.<name>]`.
fn plugin_files(j: &mut Journal, dir: &Path, blueprint: &toml::Table, on: &[&features::Feature]) -> Result<BTreeMap<String, Vec<String>>, String> {
    let defs = plugins::parse(blueprint.get("blueprint").and_then(|b| b.get("plugins")))?;
    let mut active = BTreeMap::new();
    if defs.is_empty() {
        return Ok(active);
    }
    let (program, diags, _) = crate::load::load(dir);
    if let Some(d) = diags.iter().find(|d| d.is_error()) {
        return Err(format!("the plugin points were not set up: {}: {}", d.file, d.message));
    }
    for def in defs {
        let name = def.name.clone();
        let pt = plugins::point(&program, def)?;
        let classes: Vec<(String, String)> = on.iter().flat_map(|f| f.files.iter().flat_map(|file| plugins::classes_in(&program, &pt, file).into_iter().map(move |c| (c, file.clone())))).collect();
        j.write(&dir.join(&pt.file), &plugins::render(&pt, &classes)?)?;
        for (c, _) in &classes {
            j.write(&dir.join(plugins::conformance_path(c)), &plugins::conformance(&pt.def, c))?;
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
    fn a_web_url_is_a_reference_and_a_registry() {
        let none: Vec<String> = vec![];
        for u in ["http://localhost:5173/local/blueprints/site@1", "http://localhost:5173/local/site@1"] {
            let (r, a) = from_url(u, &none).unwrap();
            assert_eq!((r.as_str(), a), ("local.site@1", vec!["--registry=http://localhost:5173".to_string()]));
        }
        assert!(from_url("http://localhost:5173/local", &none).is_err());
        let own = vec!["--registry=x".to_string()];
        assert_eq!(from_url("http://h/o/blueprints/n", &own).unwrap().1, own);
        assert_eq!(from_url("o.n@1", &none).unwrap().0, "o.n@1");
    }

    #[test]
    fn flags_are_read_from_the_arguments() {
        let a: Vec<String> = ["--with=a,b", "--without=c", "--bind=X"].iter().map(|s| s.to_string()).collect();
        let o = Opts::flags(&a);
        assert_eq!((o.with, o.without, o.binds), (vec!["a".to_string(), "b".into()], vec!["c".to_string()], vec!["X".to_string()]));
    }
}
