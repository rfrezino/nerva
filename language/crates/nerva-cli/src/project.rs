//! The project type (RFC-053): `[project] type = "app" | "contract" | "package" | "blueprint"`.
use nerva_check::Slot;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectType {
    App,
    Contract,
    Package,
    Blueprint,
}

const TYPES: &str = "app, contract, package or blueprint";

/// Contracts and packages export, so E0519 applies to them; an app and a blueprint may carry a host, usecases and a composition.
pub fn is_exporting_package(t: ProjectType) -> bool {
    matches!(t, ProjectType::Contract | ProjectType::Package)
}

/// The type of the project in `dir`: no manifest, or a manifest without `[package]` and without `type`, is an app.
pub fn project_type(dir: &Path) -> Result<ProjectType, String> {
    let Ok(text) = std::fs::read_to_string(dir.join("nerva.toml")) else { return Ok(ProjectType::App) };
    let Ok(table) = text.parse::<toml::Table>() else { return Ok(ProjectType::App) };
    let pkg = table.get("package").and_then(|p| p.as_table());
    if pkg.is_some_and(|p| p.contains_key("kind")) {
        return Err("nerva.toml: `kind` moved to `[project] type` (app, contract, package or blueprint)".into());
    }
    let declared = table.get("project").and_then(|p| p.get("type"));
    let t = match declared.map(|v| v.as_str()) {
        None => return if pkg.is_some() { Err(format!("nerva.toml: a [package] needs `[project] type` ({TYPES})")) } else { Ok(ProjectType::App) },
        Some(Some("app")) => ProjectType::App,
        Some(Some("contract")) => ProjectType::Contract,
        Some(Some("package")) => ProjectType::Package,
        Some(Some("blueprint")) => ProjectType::Blueprint,
        Some(_) => return Err(format!("nerva.toml: [project] type must be {TYPES}")),
    };
    match (t, pkg.is_some()) {
        (ProjectType::App, true) => Err("nerva.toml: type \"app\" must not have a [package] table".into()),
        (ProjectType::App, false) => Ok(t),
        (_, false) => Err(format!("nerva.toml: type \"{}\" needs a [package] table with name and version", type_name(t))),
        (_, true) => Ok(t),
    }
}

pub fn type_name(t: ProjectType) -> &'static str {
    match t {
        ProjectType::App => "app",
        ProjectType::Contract => "contract",
        ProjectType::Package => "package",
        ProjectType::Blueprint => "blueprint",
    }
}

/// What `nerva.lock` records about one adopted blueprint (`[[blueprint]]`): its package `name`, `id`, and either `sha256` of the
/// blueprint's `BLUEPRINT.json` (a copy kept in `.nerva/blueprints/<name>/`) or, with `source`, a blueprint folder read in place.
#[derive(Default, Clone)]
pub struct BlueprintLock {
    pub name: String,
    pub id: String,
    pub sha256: String,
    pub source: String,
}

fn manifest(dir: &Path) -> Option<toml::Table> {
    std::fs::read_to_string(dir.join("nerva.toml")).ok()?.parse::<toml::Table>().ok()
}

/// The package name of a blueprint id (`owner.name@version` is `name`).
pub fn id_name(id: &str) -> &str {
    let key = id.split('@').next().unwrap_or(id);
    key.split_once('.').map_or(key, |x| x.1)
}

pub fn blueprint_locks(dir: &Path) -> Vec<BlueprintLock> {
    let Some(table) = std::fs::read_to_string(dir.join("nerva.lock")).ok().and_then(|t| t.parse::<toml::Table>().ok()) else { return vec![] };
    let Some(list) = table.get("blueprint").and_then(|b| b.as_array()) else { return vec![] };
    list.iter().filter_map(|b| b.as_table()).map(|b| {
        let s = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        BlueprintLock { name: s("name"), id: s("id"), sha256: s("sha256"), source: s("source") }
    }).collect()
}

/// `[blueprints]` of the manifest in `dir`: the blueprints this app adopted, as (package name, id).
pub fn adopted(dir: &Path) -> Vec<(String, String)> {
    let Some(table) = manifest(dir) else { return vec![] };
    table.get("blueprints").and_then(|b| b.as_table()).map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
}

/// Each adopted blueprint's own `BLUEPRINT.json`: the folder it was adopted from, or the copy `nerva fetch` keeps in
/// `.nerva/blueprints/<name>/` (its checksum must match the lock). The app's `nerva.toml` is not a source of the slots (RFC-053).
/// A blueprint that cannot be read is its E0628 message, which names it.
pub fn blueprint_usages(dir: &Path) -> Vec<(String, Result<serde_json::Value, String>)> {
    let (adopted, locks) = (adopted(dir), blueprint_locks(dir));
    let mut names: Vec<&str> = adopted.iter().map(|a| a.0.as_str()).collect();
    names.extend(locks.iter().map(|l| l.name.as_str()).filter(|n| !names.contains(n)).collect::<Vec<_>>());
    names.into_iter().map(|name| {
        let (id, lock) = (adopted.iter().find(|a| a.0 == name).map(|a| a.1.clone()), locks.iter().find(|l| l.name == name));
        (name.to_string(), usage(dir, name, id, lock))
    }).collect()
}

fn usage(dir: &Path, name: &str, id: Option<String>, lock: Option<&BlueprintLock>) -> Result<serde_json::Value, String> {
    let (id, lock) = match (id, lock) {
        (None, Some(l)) => return Err(format!("this project was made from blueprint {} but `[blueprints]` no longer has `{name}`: restore it, or run `nerva blueprint detach {name} {}` to stop being based on it", l.id, dir.display())),
        (Some(id), None) => return Err(format!("nerva.lock does not record blueprint {id}: run `nerva fetch {}`", dir.display())),
        (Some(id), Some(l)) => (id, l),
        (None, None) => unreachable!("a name comes from the manifest or the lock"),
    };
    if id_name(&id) != name {
        return Err(format!("`[blueprints] {name}` is not the package name of {id} (`{}`): the key is the blueprint's package name", id_name(&id)));
    }
    if lock.id != id {
        return Err(format!("`[blueprints] {name}` is {id} but nerva.lock records {}: run `nerva fetch {}`", lock.id, dir.display()));
    }
    let file = if lock.source.is_empty() { dir.join(format!(".nerva/blueprints/{name}/BLUEPRINT.json")) } else { dir.join(&lock.source).join("BLUEPRINT.json") };
    let text = std::fs::read_to_string(&file).map_err(|_| format!("the slots of blueprint {id} are not available ({} is missing): run `nerva fetch {}`", file.display(), dir.display()))?;
    if sha(&text) != lock.sha256 {
        let what = if lock.source.is_empty() { format!("the copy of blueprint {name} in .nerva/blueprints/") } else { format!("the blueprint folder {}", lock.source) };
        return Err(format!("{what} ({id}) does not match nerva.lock: run `nerva fetch {}` to accept it", dir.display()));
    }
    serde_json::from_str(&text).map_err(|_| format!("the BLUEPRINT.json of {id} is not valid JSON"))
}

/// Writes the `[[blueprint]]` blocks of `nerva.lock` (every old one goes), leaving the rest as it is. They sit before the
/// first other array table so `fetch`, which rewrites the lock, finds them in the part it keeps.
pub fn set_blueprint_locks(dir: &Path, locks: &[BlueprintLock]) -> Result<(), String> {
    let path = dir.join("nerva.lock");
    let old = std::fs::read_to_string(&path).unwrap_or_else(|_| "# Written by `nerva fetch`. Do not edit.\n".to_string());
    let mut kept: Vec<&str> = vec![];
    let mut skipping = false;
    for l in old.lines() {
        if l.starts_with('[') {
            skipping = l.trim() == "[[blueprint]]";
        }
        if !skipping {
            kept.push(l);
        }
    }
    let mut out: Vec<String> = kept.iter().map(|l| l.to_string()).collect();
    let at = out.iter().position(|l| l.starts_with("[[")).unwrap_or(out.len());
    let mut section = vec![];
    for b in locks {
        section.extend([String::new(), "[[blueprint]]".to_string(), format!("name = {}", toml::Value::from(b.name.as_str())), format!("id = {}", toml::Value::from(b.id.as_str()))]);
        if !b.sha256.is_empty() {
            section.push(format!("sha256 = \"{}\"", b.sha256));
        }
        if !b.source.is_empty() {
            section.push(format!("source = {}", toml::Value::from(b.source.as_str())));
        }
    }
    section.push(String::new());
    out.splice(at..at, section);
    let mut text = out.join("\n");
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    let text = format!("{}\n", text.trim_end());
    if std::fs::read_to_string(&path).ok().as_deref() != Some(&text) {
        std::fs::write(&path, text).map_err(|_| "cannot write nerva.lock".to_string())?;
    }
    Ok(())
}

pub fn sha(text: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(text.as_bytes()))
}

/// The slots of every blueprint an app adopted (from the blueprints, not from the app's manifest), and whether this
/// project is an app that must fill them. A blueprint project lists its own `[blueprint] slots`, prefixed with its package name.
pub fn slots(dir: &Path) -> (Vec<Slot>, bool) {
    let usages = blueprint_usages(dir);
    if !usages.is_empty() {
        let list = usages.iter().filter_map(|(n, u)| Some((n, u.as_ref().ok()?))).flat_map(|(n, u)| u["slots"].as_array().cloned().unwrap_or_default().into_iter().filter_map(|s| usage_slot(n, &s))).collect();
        return (list, true);
    }
    let Some(table) = manifest(dir) else { return (vec![], false) };
    let prefix = table.get("package").and_then(|p| p.get("name")).and_then(|n| n.as_str()).unwrap_or("").to_string();
    let list = table.get("blueprint").and_then(|b| b.get("slots")).and_then(|s| s.as_array()).cloned().unwrap_or_default();
    (list.iter().filter_map(|s| slot(&prefix, s)).collect(), false)
}

/// A slot as `BLUEPRINT.json` lists it: `kind` is `usecase`, `class` or `contract`.
fn usage_slot(prefix: &str, s: &serde_json::Value) -> Option<Slot> {
    let text = |k: &str| s[k].as_str().map(String::from);
    let prefix = prefix.to_string();
    match s["kind"].as_str()? {
        "contract" => Some(Slot::Contract { prefix, contract: text("contract")?, class: text("class")? }),
        kind => {
            let ops = s["operations"].as_array().into_iter().flatten().filter_map(|o| o["signature"].as_str().map(String::from)).collect();
            Some(if kind == "usecase" { Slot::Usecase { prefix, class: text("class")?, ops } } else { Slot::Class { prefix, class: text("class")?, ops } })
        }
    }
}

/// `{ contract, class }` or `{ usecase, ops }`; `ops` are the signatures `nerva new --from` read from the blueprint's starter class.
fn slot(prefix: &str, s: &toml::Value) -> Option<Slot> {
    let prefix = prefix.to_string();
    if let Some(class) = s.get("usecase") {
        // a blueprint lists the starter `file` instead; its signatures are written into the app by `new --from`
        let ops = s.get("ops").and_then(|o| o.as_array()).into_iter().flatten().filter_map(|o| o.as_str().map(String::from)).collect();
        return Some(Slot::Usecase { prefix, class: class.as_str()?.into(), ops });
    }
    let class: String = s.get("class")?.as_str()?.into();
    if s.get("contract").is_none() {
        let ops = s.get("ops").and_then(|o| o.as_array()).into_iter().flatten().filter_map(|o| o.as_str().map(String::from)).collect();
        return Some(Slot::Class { prefix, class, ops });
    }
    Some(Slot::Contract { prefix, contract: s.get("contract")?.as_str()?.into(), class })
}

/// `[bind]` of the manifest: the app's pick of a blueprint when two provide one contract, as contract -> blueprint name.
pub fn picks(dir: &Path) -> std::collections::BTreeMap<String, String> {
    let Some(table) = manifest(dir) else { return Default::default() };
    table.get("bind").and_then(|b| b.as_table()).map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
}
