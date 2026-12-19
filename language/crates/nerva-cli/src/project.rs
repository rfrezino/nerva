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

/// What `nerva.lock` records about the blueprint an app came from: `[blueprint] id`, and either `sha256` of the
/// blueprint's `BLUEPRINT.json` (kept in `.nerva/blueprint/`) or, with `source`, a blueprint folder read in place.
#[derive(Default)]
pub struct BlueprintLock {
    pub id: String,
    pub sha256: String,
    pub source: String,
}

pub fn blueprint_lock(dir: &Path) -> Option<BlueprintLock> {
    let table = std::fs::read_to_string(dir.join("nerva.lock")).ok()?.parse::<toml::Table>().ok()?;
    let b = table.get("blueprint")?.as_table()?;
    let s = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    Some(BlueprintLock { id: s("id"), sha256: s("sha256"), source: s("source") })
}

/// `[project] blueprint` of the manifest in `dir`: the blueprint this app came from.
fn declared(dir: &Path) -> Option<String> {
    let table = std::fs::read_to_string(dir.join("nerva.toml")).ok()?.parse::<toml::Table>().ok()?;
    table.get("project")?.get("blueprint")?.as_str().map(String::from)
}

/// The blueprint's own `BLUEPRINT.json` for an app: the folder it was made from, or the copy `nerva fetch` keeps in
/// `.nerva/blueprint/` (its checksum must match the lock). The app's `nerva.toml` is not a source of the slots (RFC-053).
pub fn blueprint_usage(dir: &Path) -> Result<Option<serde_json::Value>, String> {
    let (id, lock) = (declared(dir), blueprint_lock(dir));
    let (id, lock) = match (id, lock) {
        (None, None) => return Ok(None),
        (None, Some(l)) => return Err(format!("this project was made from blueprint {} but `[project] blueprint` is gone: restore it, or run `nerva blueprint detach {}` to stop being based on it", l.id, dir.display())),
        (Some(id), None) => return Err(format!("nerva.lock does not record blueprint {id}: run `nerva fetch {}`", dir.display())),
        (Some(id), Some(l)) => (id, l),
    };
    if lock.id != id {
        return Err(format!("`[project] blueprint` is {id} but nerva.lock records {}: run `nerva fetch {}`", lock.id, dir.display()));
    }
    let file = if lock.source.is_empty() { dir.join(".nerva/blueprint/BLUEPRINT.json") } else { dir.join(&lock.source).join("BLUEPRINT.json") };
    let text = std::fs::read_to_string(&file).map_err(|_| format!("the slots of blueprint {id} are not available ({} is missing): run `nerva fetch {}`", file.display(), dir.display()))?;
    // a folder blueprint locked without a checksum (an older lock) is read as it is
    if (!lock.sha256.is_empty() || lock.source.is_empty()) && sha(&text) != lock.sha256 {
        let what = if lock.source.is_empty() { "the copy of blueprint in .nerva/blueprint/".to_string() } else { format!("the blueprint folder {}", lock.source) };
        return Err(format!("{what} ({id}) does not match nerva.lock: run `nerva fetch {}` to accept it", dir.display()));
    }
    serde_json::from_str(&text).map(Some).map_err(|_| format!("the BLUEPRINT.json of {id} is not valid JSON"))
}

/// Writes (or, with None, removes) the `[blueprint]` table of `nerva.lock`, leaving the rest as it is. It sits before the
/// first array table so `fetch`, which rewrites the lock, finds it in the part it keeps.
pub fn set_blueprint_lock(dir: &Path, lock: Option<&BlueprintLock>) -> Result<(), String> {
    let path = dir.join("nerva.lock");
    let old = std::fs::read_to_string(&path).unwrap_or_else(|_| "# Written by `nerva fetch`. Do not edit.\n".to_string());
    let mut kept: Vec<&str> = vec![];
    let mut skipping = false;
    for l in old.lines() {
        if l.starts_with('[') {
            skipping = l.trim() == "[blueprint]";
        }
        if !skipping {
            kept.push(l);
        }
    }
    let mut out: Vec<String> = kept.iter().map(|l| l.to_string()).collect();
    if let Some(b) = lock {
        let at = out.iter().position(|l| l.starts_with("[[")).unwrap_or(out.len());
        let mut section = vec![String::new(), "[blueprint]".to_string(), format!("id = {}", toml::Value::from(b.id.as_str()))];
        if !b.sha256.is_empty() {
            section.push(format!("sha256 = \"{}\"", b.sha256));
        }
        if !b.source.is_empty() {
            section.push(format!("source = {}", toml::Value::from(b.source.as_str())));
        }
        section.push(String::new());
        out.splice(at..at, section);
    }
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

/// The slots of the blueprint an app came from (from the blueprint, not from the app's manifest), and whether this
/// project is an app that must fill them. A blueprint project lists its own `[blueprint] slots`.
pub fn slots(dir: &Path) -> (Vec<Slot>, bool) {
    if declared(dir).is_some() || blueprint_lock(dir).is_some() {
        let list = blueprint_usage(dir).ok().flatten().and_then(|u| u["slots"].as_array().cloned()).unwrap_or_default();
        return (list.iter().filter_map(usage_slot).collect(), true);
    }
    let Ok(text) = std::fs::read_to_string(dir.join("nerva.toml")) else { return (vec![], false) };
    let Ok(table) = text.parse::<toml::Table>() else { return (vec![], false) };
    let list = table.get("blueprint").and_then(|b| b.get("slots")).and_then(|s| s.as_array()).cloned().unwrap_or_default();
    (list.iter().filter_map(slot).collect(), false)
}

/// A slot as `BLUEPRINT.json` lists it: `kind` is `usecase`, `class` or `contract`.
fn usage_slot(s: &serde_json::Value) -> Option<Slot> {
    let text = |k: &str| s[k].as_str().map(String::from);
    match s["kind"].as_str()? {
        "contract" => Some(Slot::Contract { contract: text("contract")?, class: text("class")? }),
        kind => {
            let ops = s["operations"].as_array().into_iter().flatten().filter_map(|o| o["signature"].as_str().map(String::from)).collect();
            Some(if kind == "usecase" { Slot::Usecase { class: text("class")?, ops } } else { Slot::Class { class: text("class")?, ops } })
        }
    }
}

/// `{ contract, class }` or `{ usecase, ops }`; `ops` are the signatures `nerva new --from` read from the blueprint's starter class.
fn slot(s: &toml::Value) -> Option<Slot> {
    if let Some(class) = s.get("usecase") {
        // a blueprint lists the starter `file` instead; its signatures are written into the app by `new --from`
        let ops = s.get("ops").and_then(|o| o.as_array()).into_iter().flatten().filter_map(|o| o.as_str().map(String::from)).collect();
        return Some(Slot::Usecase { class: class.as_str()?.into(), ops });
    }
    let class: String = s.get("class")?.as_str()?.into();
    if s.get("contract").is_none() {
        let ops = s.get("ops").and_then(|o| o.as_array()).into_iter().flatten().filter_map(|o| o.as_str().map(String::from)).collect();
        return Some(Slot::Class { class, ops });
    }
    Some(Slot::Contract { contract: s.get("contract")?.as_str()?.into(), class })
}
