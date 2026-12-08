use super::{package::read_pkg, Ctx};
use crate::{output::emit, registry};
use std::path::Path;

/// `nerva publish <dir> [--owner=<handle>] [--registry=<url>]`: checks the project and uploads this version.
/// Needs `NERVA_TOKEN` in the environment. Versions are immutable, so publishing twice is an error.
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
    if pkg.body.get("dependencies").is_some() {
        if let Err(m) = super::fetch::resolve_only(args, &Path::new(path).join("nerva.toml")) {
            return fail(format!("dependencies cannot be resolved: {m}"));
        }
    }
    let url = format!("{}/accounts/{owner}/{}s/{}/versions", registry::base(args), pkg.kind, pkg.name);
    match registry::post(&url, &pkg.body) {
        Ok(_) => {
            println!("published {owner}.{}@{} ({} {} files)", pkg.name, pkg.version, pkg.files.len(), pkg.kind);
            0
        }
        Err(m) => fail(m),
    }
}
