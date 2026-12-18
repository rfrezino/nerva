//! `[blueprint.features]` (RFC-053): optional parts chosen when a project is scaffolded.
//! A feature is a set of files, some `[dependencies]` keys and the `bind` lines it adds to `composition/`. The blueprint's own
//! composition has every feature on (so the blueprint checks and tests all of its code); `nerva new --from` drops the binds, the
//! imports of the files and the dependencies of a feature that is off. `publish` checks that each declared bind is in the composition.

pub struct Feature {
    pub name: String,
    pub default: bool,
    pub description: String,
    /// Keys of the blueprint's `[dependencies]` that only this feature needs.
    pub dependencies: Vec<String>,
    pub files: Vec<String>,
    /// `Contract=Implementation`: `bind Contract to Implementation` lines of the composition.
    pub binds: Vec<String>,
    /// `Contract=Fallback`: when the feature is off, its bind of `Contract` becomes a bind to `Fallback` (a class the blueprint always
    /// ships in `infra/<snake Fallback>.nrv`) instead of vanishing, for a contract the host or a usecase still needs.
    pub otherwise: Vec<String>,
}

const KEYS: [&str; 6] = ["default", "description", "dependencies", "files", "binds", "otherwise"];

/// The features of `[blueprint.features]`, in name order. Unknown keys are an error.
pub fn parse(table: Option<&toml::Value>) -> Result<Vec<Feature>, String> {
    let Some(t) = table else { return Ok(vec![]) };
    let t = t.as_table().ok_or("[blueprint.features] must be a table of `name = { ... }`")?;
    let mut out = vec![];
    for (name, v) in t {
        let v = v.as_table().ok_or_else(|| format!("[blueprint.features] {name}: must be a table"))?;
        if let Some(k) = v.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(format!("[blueprint.features] {name}: unknown key `{k}` (allowed: {})", KEYS.join(", ")));
        }
        let strs = |k: &str| -> Result<Vec<String>, String> {
            v.get(k).map_or(Ok(vec![]), |a| a.as_array().and_then(|a| a.iter().map(|s| s.as_str().map(String::from)).collect()).ok_or_else(|| format!("[blueprint.features] {name}: `{k}` must be a list of text")))
        };
        let default = match v.get("default") {
            None => false,
            Some(d) => d.as_bool().ok_or_else(|| format!("[blueprint.features] {name}: `default` must be true or false"))?,
        };
        out.push(Feature { name: name.clone(), default, description: v.get("description").and_then(|d| d.as_str()).unwrap_or("").to_string(), dependencies: strs("dependencies")?, files: strs("files")?, binds: strs("binds")?, otherwise: strs("otherwise")? });
    }
    Ok(out)
}

/// The names to turn on: the defaults plus `with`, minus `without`. An unknown name lists the valid ones.
pub fn choose(features: &[Feature], with: &[String], without: &[String]) -> Result<Vec<String>, String> {
    let valid = || features.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
    if let Some(u) = with.iter().chain(without).find(|n| !features.iter().any(|f| &f.name == *n)) {
        return Err(format!("unknown feature `{u}`; this blueprint has: {}", if features.is_empty() { "none".to_string() } else { valid() }));
    }
    if let Some(n) = with.iter().find(|n| without.contains(n)) {
        return Err(format!("feature `{n}` is both in --with and --without"));
    }
    Ok(features.iter().filter(|f| (f.default || with.contains(&f.name)) && !without.contains(&f.name)).map(|f| f.name.clone()).collect())
}

/// Splits a comma list (`--with=a,b`).
pub fn list(value: Option<&str>) -> Vec<String> {
    value.into_iter().flat_map(|v| v.split(',')).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

/// The module an `infra/x.nrv` file is imported as.
fn module(file: &str) -> String {
    file.trim_end_matches(".nrv").replace('/', ".")
}

/// `text` (a composition file) as the project needs it: the binds and imports of the features in `off` are dropped, or swapped for
/// their `otherwise` fallback.
pub fn filter(text: &str, off: &[&Feature]) -> String {
    let fallback = |f: &Feature, contract: &str| f.otherwise.iter().filter_map(|o| o.split_once('=')).find(|(c, _)| *c == contract).map(|(_, i)| i.to_string());
    let mut out = String::new();
    let mut done: Vec<&str> = vec![];
    for line in text.lines() {
        let t = line.trim();
        let mut replaced = None;
        let mut dropped = false;
        for f in off {
            for (c, i) in f.binds.iter().filter_map(|b| b.split_once('=')) {
                if t == format!("bind {c} to {i}") {
                    dropped = true;
                    replaced = fallback(f, c).map(|fb| format!("{}bind {c} to {fb}", &line[..line.len() - line.trim_start().len()]));
                }
            }
            if f.files.iter().any(|x| t == format!("import {}", module(x))) {
                dropped = true;
                if !done.contains(&f.name.as_str()) {
                    done.push(&f.name);
                    for fb in f.otherwise.iter().filter_map(|o| o.split_once('=')) {
                        out += &format!("import infra.{}\n", nerva_check::snake_case(fb.1));
                    }
                }
            }
        }
        match (dropped, replaced) {
            (_, Some(r)) => out += &format!("{r}\n"),
            (true, None) => {}
            (false, _) => out += &format!("{line}\n"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, default: bool) -> Feature {
        Feature { name: name.into(), default, description: String::new(), dependencies: vec![], files: vec![], binds: vec![], otherwise: vec![] }
    }

    #[test]
    fn choose_applies_defaults_with_and_without() {
        let fs = [f("a", true), f("b", false)];
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(choose(&fs, &[], &[]).unwrap(), ["a"]);
        assert_eq!(choose(&fs, &s(&["b"]), &s(&["a"])).unwrap(), ["b"]);
        assert!(choose(&fs, &s(&["zzz"]), &[]).unwrap_err().contains("a, b"));
        assert!(choose(&fs, &s(&["b"]), &s(&["b"])).is_err());
    }

    #[test]
    fn filter_drops_what_is_off_or_swaps_it_for_its_fallback() {
        let off = Feature { files: vec!["infra/x.nrv".into()], binds: vec!["C=X".into(), "D=Y".into()], otherwise: vec!["C=NoX".into()], ..f("x", false) };
        let t = "import infra.x\nimport infra.z\ncomposition S {\n  bind C to X\n  bind D to Y\n  bind E to Z\n}\n";
        assert_eq!(filter(t, &[&off]), "import infra.no_x\nimport infra.z\ncomposition S {\n  bind C to NoX\n  bind E to Z\n}\n");
        assert_eq!(filter(t, &[]), t);
    }
}
