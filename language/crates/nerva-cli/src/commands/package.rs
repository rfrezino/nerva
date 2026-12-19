use super::Ctx;
use crate::{load::read_inputs, output::emit};
use crate::registry::checksum;
use std::path::{Path, PathBuf};

fn text(t: &toml::Table, key: &str) -> Option<String> {
    t.get(key).and_then(|v| v.as_str()).map(str::to_string)
}

/// What `package` and `publish` both need: the manifest's identity, the files that ship and the publish body.
pub(crate) struct Pkg {
    pub name: String,
    pub version: String,
    pub kind: String,
    pub owner: Option<String>,
    pub files: Vec<(String, String)>,
    pub body: serde_json::Value,
}

/// The `.nrvpkg` bytes: a tar.gz of `<name>-<version>/<path>` files, the same input giving the same bytes.
pub(super) fn archive_bytes(name: &str, version: &str, files: &[(String, String)]) -> std::io::Result<Vec<u8>> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(vec![], flate2::Compression::default()));
    for (p, c) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(c.len() as u64);
        h.set_mode(0o644);
        h.set_mtime(0); // same input, same archive
        h.set_cksum();
        tar.append_data(&mut h, format!("{name}-{version}/{p}"), c.as_bytes())?;
    }
    tar.into_inner()?.finish()
}

pub(crate) fn read_pkg(dir: &Path) -> Result<Pkg, String> {
    let manifest = std::fs::read_to_string(dir.join("nerva.toml")).map_err(|_| "no nerva.toml in the project".to_string())?;
    let table = manifest.parse::<toml::Table>().map_err(|_| "nerva.toml is not valid TOML".to_string())?;
    let (kind, blueprint) = match crate::project::project_type(dir)? {
        crate::project::ProjectType::Contract => ("contract", false),
        crate::project::ProjectType::Package => ("package", false),
        crate::project::ProjectType::Blueprint => ("blueprint", true),
        crate::project::ProjectType::App => return Err("nerva package needs `[project] type` contract, package or blueprint".into()),
    };
    let pkg = table.get("package").and_then(|p| p.as_table().cloned()).ok_or("nerva.toml needs a [package] table with name and version")?;
    let (Some(name), Some(version)) = (text(&pkg, "name"), text(&pkg, "version")) else { return Err("[package] needs name and version".into()) };
    if let Some(n) = pkg.get("nerva") {
        n.as_str().ok_or("[package] nerva: must be a version requirement string like \">=0.4\"".to_string()).and_then(|r| crate::registry::semver::Req::parse(r).map_err(|m| format!("[package] nerva: {m}")))?;
    }
    let (inputs, _) = read_inputs(dir);
    let mut files: Vec<(String, String)> = inputs.into_iter().filter(|i| !i.2 && !i.0.starts_with("tests/")).map(|i| (i.0, i.1)).collect();
    files.push(("nerva.toml".into(), manifest));
    if blueprint {
        let miss = match std::fs::read_to_string(dir.join("ARCHITECTURE.md")) {
            Ok(a) => {
                let m = crate::blueprint::architecture::missing(&a);
                files.push(("ARCHITECTURE.md".into(), a));
                m
            }
            Err(_) => crate::blueprint::architecture::HEADINGS.to_vec(),
        };
        if !miss.is_empty() {
            return Err(format!("blueprint needs ARCHITECTURE.md with these sections: {}; see `nerva blueprint prompt {}`", miss.join(", "), dir.display()));
        }
        let facts = crate::blueprint::manifest::collect(dir)?;
        if facts.guidance.trim().is_empty() {
            return Err(format!("blueprint needs GUIDANCE.md (not empty): what it uses, the versions that matter and how an agent uses it; see `nerva blueprint prompt {}`", dir.display()));
        }
        files.push(("GUIDANCE.md".into(), facts.guidance.clone()));
        let fix = format!("run `nerva blueprint explain {} --write`", dir.display());
        if let Some((stale, _)) = facts.stale.first() {
            return Err(format!("{stale} is out of date (it is generated from the plugin classes): {fix}"));
        }
        let want = facts.file_text();
        match std::fs::read_to_string(dir.join("BLUEPRINT.json")) {
            Ok(have) if have == want => files.push(("BLUEPRINT.json".into(), have)),
            Ok(have) => {
                let diff = have.lines().zip(want.lines()).enumerate().find(|(_, (h, w))| h != w).map(|(n, (_, w))| format!(" (line {} should be `{}`)", n + 1, w.trim())).unwrap_or_default();
                return Err(format!("BLUEPRINT.json is out of date{diff}: {fix}"));
            }
            Err(_) => return Err(format!("BLUEPRINT.json is missing: {fix}")),
        }
    }
    if let Ok(readme) = std::fs::read_to_string(dir.join("README.md")) {
        files.push(("README.md".into(), readme));
    }
    files.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut body = serde_json::json!({
        "version": version,
        "description": text(&pkg, "description").unwrap_or_default(),
        "files": files.iter().map(|(p, c)| serde_json::json!({"path": p, "content": c})).collect::<Vec<_>>(),
    });
    for k in ["license", "repository", "homepage", "keywords", "satisfies"] {
        if let Some(v) = pkg.get(k) {
            body[k] = serde_json::to_value(v).unwrap_or_default();
        }
    }
    // a blueprint's dependencies travel in its nerva.toml and are fetched by `nerva new --from`; the registry keeps no graph for them
    if let Some(deps) = table.get("dependencies").and_then(|d| d.as_table()).filter(|_| !blueprint) {
        let refs: Vec<&str> = deps.values().filter_map(|v| v.as_str().or_else(|| v.get("ref")?.as_str())).collect();
        body["dependencies"] = serde_json::json!(refs);
    }
    body["archive"] = serde_json::json!(hex::encode(archive_bytes(&name, &version, &files).map_err(|e| format!("cannot build the archive: {e}"))?));
    Ok(Pkg { owner: text(&pkg, "owner"), name, version, kind: kind.into(), files, body })
}

/// `nerva package <dir> [--out=<file>] [--body]`: checks the project, then writes `<name>-<version>.nrvpkg`
/// (a tar.gz of the sources, `nerva.toml` and `README.md`; tests stay out, like `cargo package`).
/// With `--body` it prints the registry's publish request body (with the archive as hex) instead of writing the archive.
pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, diags, failed, .. } = c;
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let fail = |m: String| {
        eprintln!("nerva package: {m}");
        1
    };
    let Pkg { name, version, files, body, .. } = match read_pkg(Path::new(path)) {
        Ok(p) => p,
        Err(m) => return fail(m),
    };
    if args.iter().any(|a| a == "--body") {
        println!("{body}");
        return 0;
    }

    let out = args.iter().find_map(|a| a.strip_prefix("--out=")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{name}-{version}.nrvpkg")));
    if let Err(e) = archive_bytes(&name, &version, &files).and_then(|b| std::fs::write(&out, b)) {
        return fail(format!("cannot write {}: {e}", out.display()));
    }
    let bytes: usize = files.iter().map(|f| f.1.len()).sum();
    println!("packaged {} ({} files, {} bytes of source)\nsha256 {}", out.display(), files.len(), bytes, checksum(&files));
    0
}
