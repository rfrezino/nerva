//! The project type (RFC-053): `[project] type = "app" | "contract" | "package" | "solution"`.
use nerva_check::Slot;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectType {
    App,
    Contract,
    Package,
    Solution,
}

const TYPES: &str = "app, contract, package or solution";

/// Contracts and packages export, so E0519 applies to them; an app and a solution may carry a host, usecases and a composition.
pub fn is_exporting_package(t: ProjectType) -> bool {
    matches!(t, ProjectType::Contract | ProjectType::Package)
}

/// The type of the project in `dir`: no manifest, or a manifest without `[package]` and without `type`, is an app.
pub fn project_type(dir: &Path) -> Result<ProjectType, String> {
    let Ok(text) = std::fs::read_to_string(dir.join("nerva.toml")) else { return Ok(ProjectType::App) };
    let Ok(table) = text.parse::<toml::Table>() else { return Ok(ProjectType::App) };
    let pkg = table.get("package").and_then(|p| p.as_table());
    if pkg.is_some_and(|p| p.contains_key("kind")) {
        return Err("nerva.toml: `kind` moved to `[project] type` (app, contract, package or solution)".into());
    }
    let declared = table.get("project").and_then(|p| p.get("type"));
    let t = match declared.map(|v| v.as_str()) {
        None => return if pkg.is_some() { Err(format!("nerva.toml: a [package] needs `[project] type` ({TYPES})")) } else { Ok(ProjectType::App) },
        Some(Some("app")) => ProjectType::App,
        Some(Some("contract")) => ProjectType::Contract,
        Some(Some("package")) => ProjectType::Package,
        Some(Some("solution")) => ProjectType::Solution,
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
        ProjectType::Solution => "solution",
    }
}

/// What `nerva.lock` records about one adopted solution (`[[solution]]`): its package `name`, `id`, and either `sha256` of the
/// solution's `SOLUTION.json` (a copy kept in `.nerva/solutions/<name>/`) or, with `source`, a solution folder read in place.
#[derive(Default, Clone)]
pub struct SolutionLock {
    pub name: String,
    pub id: String,
    pub sha256: String,
    pub source: String,
}

fn manifest(dir: &Path) -> Option<toml::Table> {
    std::fs::read_to_string(dir.join("nerva.toml")).ok()?.parse::<toml::Table>().ok()
}

/// The package name of a solution id (`owner.name@version` is `name`).
pub fn id_name(id: &str) -> &str {
    let key = id.split('@').next().unwrap_or(id);
    key.split_once('.').map_or(key, |x| x.1)
}

pub fn solution_locks(dir: &Path) -> Vec<SolutionLock> {
    let Some(table) = std::fs::read_to_string(dir.join("nerva.lock")).ok().and_then(|t| t.parse::<toml::Table>().ok()) else { return vec![] };
    let Some(list) = table.get("solution").and_then(|b| b.as_array()) else { return vec![] };
    list.iter().filter_map(|b| b.as_table()).map(|b| {
        let s = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        SolutionLock { name: s("name"), id: s("id"), sha256: s("sha256"), source: s("source") }
    }).collect()
}

/// `[solutions]` of the manifest in `dir`: the solutions this app adopted, as (package name, id).
pub fn adopted(dir: &Path) -> Vec<(String, String)> {
    let Some(table) = manifest(dir) else { return vec![] };
    table.get("solutions").and_then(|b| b.as_table()).map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
}

/// Each adopted solution's own `SOLUTION.json`: the folder it was adopted from, or the copy `nerva fetch` keeps in
/// `.nerva/solutions/<name>/` (its checksum must match the lock). The app's `nerva.toml` is not a source of the slots (RFC-053).
/// A solution that cannot be read is its E0628 message, which names it.
pub fn solution_usages(dir: &Path) -> Vec<(String, Result<serde_json::Value, String>)> {
    let (adopted, locks) = (adopted(dir), solution_locks(dir));
    let mut names: Vec<&str> = adopted.iter().map(|a| a.0.as_str()).collect();
    names.extend(locks.iter().map(|l| l.name.as_str()).filter(|n| !names.contains(n)).collect::<Vec<_>>());
    names.into_iter().map(|name| {
        let (id, lock) = (adopted.iter().find(|a| a.0 == name).map(|a| a.1.clone()), locks.iter().find(|l| l.name == name));
        (name.to_string(), usage(dir, name, id, lock))
    }).collect()
}

fn usage(dir: &Path, name: &str, id: Option<String>, lock: Option<&SolutionLock>) -> Result<serde_json::Value, String> {
    let (id, lock) = match (id, lock) {
        (None, Some(l)) => return Err(format!("this project was made from solution {} but `[solutions]` no longer has `{name}`: restore it, or run `nerva solution detach {name} {}` to stop being based on it", l.id, dir.display())),
        (Some(id), None) => return Err(format!("nerva.lock does not record solution {id}: run `nerva fetch {}`", dir.display())),
        (Some(id), Some(l)) => (id, l),
        (None, None) => unreachable!("a name comes from the manifest or the lock"),
    };
    if id_name(&id) != name {
        return Err(format!("`[solutions] {name}` is not the package name of {id} (`{}`): the key is the solution's package name", id_name(&id)));
    }
    if lock.id != id {
        return Err(format!("`[solutions] {name}` is {id} but nerva.lock records {}: run `nerva fetch {}`", lock.id, dir.display()));
    }
    let file = if lock.source.is_empty() { dir.join(format!(".nerva/solutions/{name}/SOLUTION.json")) } else { dir.join(&lock.source).join("SOLUTION.json") };
    let text = std::fs::read_to_string(&file).map_err(|_| format!("the slots of solution {id} are not available ({} is missing): run `nerva fetch {}`", file.display(), dir.display()))?;
    if sha(&text) != lock.sha256 {
        let what = if lock.source.is_empty() { format!("the copy of solution {name} in .nerva/solutions/") } else { format!("the solution folder {}", lock.source) };
        return Err(format!("{what} ({id}) does not match nerva.lock: run `nerva fetch {}` to accept it", dir.display()));
    }
    serde_json::from_str(&text).map_err(|_| format!("the SOLUTION.json of {id} is not valid JSON"))
}

/// Writes the `[[solution]]` blocks of `nerva.lock` (every old one goes), leaving the rest as it is. They sit before the
/// first other array table so `fetch`, which rewrites the lock, finds them in the part it keeps.
pub fn set_solution_locks(dir: &Path, locks: &[SolutionLock]) -> Result<(), String> {
    let path = dir.join("nerva.lock");
    let old = std::fs::read_to_string(&path).unwrap_or_else(|_| "# Written by `nerva fetch`. Do not edit.\n".to_string());
    let mut kept: Vec<&str> = vec![];
    let mut skipping = false;
    for l in old.lines() {
        if l.starts_with('[') {
            skipping = l.trim() == "[[solution]]";
        }
        if !skipping {
            kept.push(l);
        }
    }
    let mut out: Vec<String> = kept.iter().map(|l| l.to_string()).collect();
    let at = out.iter().position(|l| l.starts_with("[[")).unwrap_or(out.len());
    let mut section = vec![];
    for b in locks {
        section.extend([String::new(), "[[solution]]".to_string(), format!("name = {}", toml::Value::from(b.name.as_str())), format!("id = {}", toml::Value::from(b.id.as_str()))]);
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

/// The slots of every solution an app adopted (from the solutions, not from the app's manifest), and whether this
/// project is an app that must fill them. A solution project lists its own `[solution] slots`, prefixed with its package name.
pub fn slots(dir: &Path) -> (Vec<Slot>, bool) {
    let usages = solution_usages(dir);
    if !usages.is_empty() {
        let list = usages.iter().filter_map(|(n, u)| Some((n, u.as_ref().ok()?))).flat_map(|(n, u)| u["slots"].as_array().cloned().unwrap_or_default().into_iter().filter_map(|s| usage_slot(n, &s))).collect();
        return (list, true);
    }
    let Some(table) = manifest(dir) else { return (vec![], false) };
    let prefix = table.get("package").and_then(|p| p.get("name")).and_then(|n| n.as_str()).unwrap_or("").to_string();
    let list = table.get("solution").and_then(|b| b.get("slots")).and_then(|s| s.as_array()).cloned().unwrap_or_default();
    (list.iter().filter_map(|s| slot(&prefix, s)).collect(), false)
}

/// A slot as `SOLUTION.json` lists it: `kind` is `usecase`, `class` or `contract`.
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

/// `{ contract, class }` or `{ usecase, ops }`; `ops` are the signatures `nerva new --from` read from the solution's starter class.
fn slot(prefix: &str, s: &toml::Value) -> Option<Slot> {
    let prefix = prefix.to_string();
    if let Some(class) = s.get("usecase") {
        // a solution lists the starter `file` instead; its signatures are written into the app by `new --from`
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

/// `[bind]` of the manifest: the app's pick of a solution when two provide one contract, as contract -> solution name.
pub fn picks(dir: &Path) -> std::collections::BTreeMap<String, String> {
    let Some(table) = manifest(dir) else { return Default::default() };
    table.get("bind").and_then(|b| b.as_table()).map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
}
