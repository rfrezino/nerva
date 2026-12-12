//! The only `git` calls `review` makes: read-only (`rev-parse`, `ls-tree`, `show`), run inside the project folder
//! so every path git prints is relative to the project.
use std::path::Path;
use std::process::Command;

fn git(dir: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// The commit `base` names, or the usage error to print.
pub(super) fn resolve(dir: &str, base: &str) -> Result<String, String> {
    if !Path::new(dir).is_dir() {
        return Err("review needs a project folder, not a single file".into());
    }
    git(dir, &["rev-parse", "--show-toplevel"]).map_err(|_| format!("`{dir}` is not inside a git repository"))?;
    if base.starts_with('-') {
        return Err(format!("`{base}` is not a revision"));
    }
    let spec = format!("{base}^{{commit}}");
    let out = git(dir, &["rev-parse", "--verify", "--quiet", &spec]).map_err(|_| format!("unknown revision `{base}`"))?;
    Ok(String::from_utf8_lossy(&out).trim().to_string())
}

/// Every `.nrv` file of the project at `commit` (dot-folders skipped, as for the working tree): name and text.
pub(super) fn files_at(dir: &str, commit: &str) -> Result<Vec<(String, String)>, String> {
    let list = git(dir, &["ls-tree", "-r", "-z", "--name-only", commit, "--", "."])?;
    let mut out = vec![];
    for name in String::from_utf8_lossy(&list).split('\0').filter(|n| (n.ends_with(".nrv") || n.ends_with(".nrvt")) && !n.split('/').any(|s| s.starts_with('.'))) {
        let text = git(dir, &["show", &format!("{commit}:./{name}")])?;
        out.push((name.to_string(), String::from_utf8_lossy(&text).into_owned()));
    }
    Ok(out)
}
