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

/// The slots of `[blueprint] slots`, and whether this project is an app that must fill them (`[project] blueprint` records where it came from).
pub fn slots(dir: &Path) -> (Vec<Slot>, bool) {
    let Ok(text) = std::fs::read_to_string(dir.join("nerva.toml")) else { return (vec![], false) };
    let Ok(table) = text.parse::<toml::Table>() else { return (vec![], false) };
    let app = table.get("project").and_then(|p| p.get("blueprint")).is_some();
    let list = table.get("blueprint").and_then(|b| b.get("slots")).and_then(|s| s.as_array()).cloned().unwrap_or_default();
    (list.iter().filter_map(slot).collect(), app)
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
