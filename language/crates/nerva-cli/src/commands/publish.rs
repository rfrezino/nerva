use super::{package::read_pkg, Ctx};
use crate::{output::emit, registry};
use std::path::Path;

/// `nerva publish <dir> [--owner=<handle>] [--registry=<url>]`: checks the project and uploads this version.
/// The API key comes from `nerva login` (or `NERVA_TOKEN`); `--registry=` takes a name or a URL. Versions are immutable, so publishing twice is an error.
pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, diags, failed, .. } = c;
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let fail = |m: String| {
        eprintln!("nerva publish: {m}");
        1
    };
    let pkg = match read_pkg(Path::new(path)) {
        Ok(p) => p,
        Err(m) => return fail(m),
    };
    let Some(owner) = args.iter().find_map(|a| a.strip_prefix("--owner=")).map(str::to_string).or(pkg.owner.clone()) else {
        return fail("give the account with --owner=<handle> or `owner` in [package]".into());
    };
    if pkg.kind == "blueprint" && std::fs::read_to_string(Path::new(path).join("nerva.toml")).ok().and_then(|t| t.parse::<toml::Table>().ok()).is_some_and(|t| t.contains_key("packages")) {
        return fail("a published blueprint cannot use parts from folders ([packages]): they only exist on this machine; publish them to a registry and list them in [dependencies], or use the blueprint with `nerva new --from <folder>`".into());
    }
    if pkg.body.get("dependencies").is_some() {
        if let Err(m) = super::fetch::resolve_only(args, &Path::new(path).join("nerva.toml")) {
            return fail(format!("dependencies cannot be resolved: {m}"));
        }
    }
    let (reg, key) = match registry::config::Registries::load(Path::new(path)).and_then(|r| r.pick(args)) {
        Ok(p) => p,
        Err(m) => return fail(m),
    };
    let Some(token) = registry::config::token(&key) else {
        return fail(format!("no API key for {key}: run `nerva login{}` (or set NERVA_TOKEN)", if key == reg { format!(" --registry={reg}") } else { format!(" {key}") }));
    };
    let url = format!("{}/accounts/{owner}/{}s/{}/versions", registry::api(&reg), pkg.kind, pkg.name);
    match registry::post(&url, &pkg.body, &token) {
        Ok(_) => {
            println!("published {owner}.{}@{} ({} {} files)", pkg.name, pkg.version, pkg.files.len(), pkg.kind);
            0
        }
        Err(m) => fail(m),
    }
}
