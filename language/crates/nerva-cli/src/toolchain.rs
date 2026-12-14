//! Toolchain pin and launcher (RFC-019, local-directory source). A project pins `[project] nerva = "N.N.N"`;
//! the same binary is launcher and toolchain: it resolves the version, installs it from
//! `NERVA_TOOLCHAIN_REGISTRY` when missing and execs `~/.nerva/toolchains/<v>/nerva`.
use crate::commands::unpack_raw;
use crate::registry::semver::Version;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

const LOCK_HEADER: &str = "# Written by `nerva fetch`. Do not edit.\n";

/// `[project] nerva` of `<dir>/nerva.toml`: Ok(None) when there is no manifest or no pin.
pub(crate) fn read_pin(dir: &Path) -> Result<Option<String>, String> {
    let Ok(text) = std::fs::read_to_string(dir.join("nerva.toml")) else { return Ok(None) };
    let table = text.parse::<toml::Table>().map_err(|_| "nerva.toml is not valid TOML".to_string())?;
    let Some(v) = table.get("project").and_then(|p| p.get("nerva")) else { return Ok(None) };
    match v.as_str() {
        Some(s) if exact(s) => Ok(Some(s.to_string())),
        _ => Err(format!("nerva.toml: [project] nerva must be an exact version like \"0.4.2\" (got `{}`)", v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))),
    }
}

fn exact(s: &str) -> bool {
    s.split('-').next().is_some_and(|core| core.split('.').count() == 3) && Version::parse(s).is_ok()
}

pub(crate) fn home() -> Option<PathBuf> {
    match std::env::var_os("NERVA_HOME").filter(|h| !h.is_empty()) {
        Some(h) => Some(h.into()),
        None => std::env::var_os("HOME").filter(|h| !h.is_empty()).map(|h| PathBuf::from(h).join(".nerva")),
    }
}

pub(crate) fn triple() -> Result<String, String> {
    let arch = match std::env::consts::ARCH {
        a @ ("aarch64" | "x86_64") => a,
        _ => return Err("toolchains are not supported on this platform yet".into()),
    };
    match std::env::consts::OS {
        "macos" => Ok(format!("{arch}-apple-darwin")),
        "linux" => Ok(format!("{arch}-unknown-linux-gnu")),
        _ => Err("toolchains are not supported on this platform yet".into()),
    }
}

pub(crate) fn find_project(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors().find(|d| d.join("nerva.toml").is_file()).map(Path::to_path_buf)
}

/// Installed versions, oldest first.
pub(crate) fn installed(home: &Path) -> Vec<String> {
    let mut vs: Vec<(Version, String)> = std::fs::read_dir(home.join("toolchains"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("nerva").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && exact(n))
        .filter_map(|n| Some((Version::parse(&n).ok()?, n)))
        .collect();
    vs.sort();
    vs.into_iter().map(|v| v.1).collect()
}

/// Which version runs: `+version`, then `NERVA_TOOLCHAIN`, then the pin, then the newest of installed and own.
/// The bool says the version came from the pin.
fn resolve(plus: Option<&str>, env: Option<&str>, pin: Option<&str>, installed: &[String], own: &str) -> (String, bool) {
    if let Some(p) = plus {
        return (p.into(), false);
    }
    if let Some(e) = env.filter(|e| !e.is_empty() && *e != "off") {
        return (e.into(), false);
    }
    if let Some(p) = pin {
        return (p.into(), true);
    }
    let own_s = own.to_string();
    let newest = installed.iter().chain([&own_s]).filter_map(|v| Some((Version::parse(v).ok()?, v))).max();
    (newest.map(|n| n.1.clone()).unwrap_or_else(|| own.into()), false)
}

/// Called from `main` after the embedded-program check. `Some(code)` means the launcher is done (it failed, or
/// the exec failed; a successful exec never returns). `None` runs this binary in-process, with any `+version`
/// token already removed from `args`.
pub(crate) fn launch(args: &mut Vec<String>) -> Option<i32> {
    if std::env::var_os("NERVA_TOOLCHAIN_ACTIVE").is_some() || args.first().is_some_and(|a| a == "toolchain") {
        return None;
    }
    let plus = match args.first().and_then(|a| a.strip_prefix('+')).map(str::to_string) {
        Some(p) if exact(&p) => {
            args.remove(0);
            Some(p)
        }
        Some(p) => {
            eprintln!("nerva: `+{p}` must be an exact version like +0.4.2");
            return Some(1);
        }
        None => None,
    };
    let home = home()?;
    let cwd = std::env::current_dir().ok()?;
    let project = find_project(&cwd);
    let pin = match project.as_deref().map(read_pin).transpose() {
        Ok(p) => p.flatten(),
        Err(m) => {
            eprintln!("nerva: {m}");
            return Some(1);
        }
    };
    let env = std::env::var("NERVA_TOOLCHAIN").ok();
    let (v, from_pin) = resolve(plus.as_deref(), env.as_deref(), pin.as_deref(), &installed(&home), VERSION);
    if v == VERSION {
        return None;
    }
    let lock = project.filter(|_| from_pin).map(|p| p.join("nerva.lock"));
    let bin = home.join("toolchains").join(&v).join("nerva");
    if !bin.is_file() {
        if std::env::var("CI").is_ok_and(|c| c == "true") || env.as_deref() == Some("off") {
            eprintln!("nerva: toolchain {v} is not installed and downloads are disabled; run `nerva toolchain fetch`");
            return Some(1);
        }
        if let Err(m) = ensure(&home, &v, lock.as_deref(), true) {
            eprintln!("nerva: {m}");
            return Some(1);
        }
    } else if let (Some(l), Ok(t)) = (&lock, triple()) {
        let have = std::fs::read_to_string(home.join("toolchains").join(&v).join("archive.sha256")).unwrap_or_default();
        if let Some((_, _, sha)) = lock_toolchains(l).into_iter().find(|e| e.0 == v && e.1 == t).filter(|e| e.2 != have.trim()) {
            eprintln!("nerva: toolchain {v} does not match nerva.lock (lock has {sha}, installed has {})", have.trim());
            return Some(1);
        }
    }
    Some(exec(&bin, &v, args))
}

#[cfg(unix)]
fn exec(bin: &Path, v: &str, args: &[String]) -> i32 {
    use std::os::unix::process::CommandExt;
    let e = std::process::Command::new(bin).args(args).env("NERVA_TOOLCHAIN_ACTIVE", "1").exec();
    eprintln!("nerva: cannot run toolchain {v}: {e}");
    1
}

#[cfg(not(unix))]
fn exec(_: &Path, _: &str, _: &[String]) -> i32 {
    eprintln!("nerva: toolchains are not supported on this platform yet");
    1
}

struct Guard(PathBuf);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// Installs toolchain `v` from the directory source when missing (verified, atomic, one installer at a time).
pub(crate) fn ensure(home: &Path, v: &str, lock: Option<&Path>, announce: bool) -> Result<PathBuf, String> {
    let triple = triple()?;
    let dest = home.join("toolchains").join(v);
    let bin = dest.join("nerva");
    let locked = lock.map(lock_toolchains).unwrap_or_default().into_iter().find(|e| e.0 == v && e.1 == triple).map(|e| e.2);
    let record = |sha: &str| match lock {
        Some(l) if locked.is_none() => set_lock_toolchain(l, v, &triple, sha),
        _ => Ok(()),
    };
    let toolchains = home.join("toolchains");
    std::fs::create_dir_all(&toolchains).map_err(|e| format!("cannot create {}: {e}", toolchains.display()))?;
    let lockdir = toolchains.join(format!(".{v}.lock"));
    let mut waited = 0;
    let _guard = loop {
        match std::fs::create_dir(&lockdir) {
            Ok(()) => break Guard(lockdir.clone()),
            Err(_) if lockdir.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 600) => {
                let _ = std::fs::remove_dir(&lockdir);
            }
            Err(_) if waited >= 600 => return Err(format!("timed out waiting for another install of toolchain {v}")),
            Err(_) => {
                waited += 1;
                // Shortcut: mkdir mutex, not flock; upgrade with a file lock once the toolchain has one (rustc >= 1.89)
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    };
    if bin.is_file() {
        let sha = std::fs::read_to_string(dest.join("archive.sha256")).unwrap_or_default();
        record(sha.trim())?;
        return Ok(bin);
    }
    let src = match std::env::var("NERVA_TOOLCHAIN_REGISTRY") {
        Ok(s) if s.starts_with("http") => return Err("only a local directory is supported yet".into()),
        Ok(s) if !s.is_empty() => PathBuf::from(s).join(&triple).join(v),
        _ => return Err("no toolchain source is configured (set NERVA_TOOLCHAIN_REGISTRY to a directory; registry-hosted toolchains are not available yet)".into()),
    };
    let bytes = std::fs::read(src.join("nerva.tar.gz")).map_err(|e| format!("toolchain {v} ({triple}) is not in the source: {e}"))?;
    let want = std::fs::read_to_string(src.join("nerva.tar.gz.sha256")).map_err(|e| format!("toolchain {v}: no sha256 file in the source: {e}"))?;
    let want = want.trim().to_lowercase();
    if announce {
        eprintln!("nerva: installing toolchain {v} ({triple}, {} MB)", bytes.len().div_ceil(1_000_000));
    }
    let sha = hex::encode(Sha256::digest(&bytes));
    if sha != want {
        return Err(format!("toolchain {v}: the archive does not match its sha256 (source says {want}, archive is {sha})"));
    }
    if let Some(l) = locked.as_ref().filter(|l| **l != sha) {
        return Err(format!("toolchain {v} changed at its source (nerva.lock has {l}, the source has {sha})"));
    }
    let files = unpack_raw(&bytes, &format!("nerva-{v}-{triple}/")).map_err(|m| format!("toolchain {v}: {m}"))?;
    let [(name, body)] = files.as_slice() else { return Err(format!("toolchain {v}: the archive must hold exactly one file, nerva")) };
    if name != "nerva" {
        return Err(format!("toolchain {v}: the archive must hold exactly one file, nerva"));
    }
    let staging = toolchains.join(format!(".{v}.staging-{}", std::process::id()));
    let install = || -> Result<(), String> {
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        std::fs::write(staging.join("nerva"), body).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(staging.join("nerva"), std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        std::fs::write(staging.join("archive.sha256"), &sha).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&staging, &dest).map_err(|e| e.to_string())
    };
    if let Err(e) = install() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("cannot install toolchain {v}: {e}"));
    }
    record(&sha)?;
    Ok(bin)
}

/// `(version, target, sha256)` of the `[[toolchain]]` entries of a lock file.
pub(crate) fn lock_toolchains(path: &Path) -> Vec<(String, String, String)> {
    let table = std::fs::read_to_string(path).ok().and_then(|t| t.parse::<toml::Table>().ok()).unwrap_or_default();
    let s = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    table.get("toolchain").and_then(|p| p.as_array()).into_iter().flatten().filter_map(|p| p.as_table()).map(|t| (s(t, "version"), s(t, "target"), s(t, "sha256"))).collect()
}

/// The lock text from the first `[[toolchain]]` line on (empty when there is none).
pub(crate) fn toolchain_tail(text: &str) -> &str {
    if text.starts_with("[[toolchain]]") {
        text
    } else {
        text.find("\n[[toolchain]]").map(|i| &text[i + 1..]).unwrap_or("")
    }
}

fn set_lock_toolchain(path: &Path, v: &str, target: &str, sha: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| LOCK_HEADER.to_string());
    let head = text[..text.len() - toolchain_tail(&text).len()].trim_end();
    let mut entries = lock_toolchains(path);
    entries.retain(|e| !(e.0 == v && e.1 == target));
    entries.push((v.into(), target.into(), sha.into()));
    entries.sort_by(|a, b| (Version::parse(&a.0).ok(), &a.1).cmp(&(Version::parse(&b.0).ok(), &b.1)));
    let mut out = format!("{head}\n");
    for (v, t, s) in entries {
        out += &format!("\n[[toolchain]]\nversion = \"{v}\"\ntarget = \"{t}\"\nsha256 = \"{s}\"\n");
    }
    std::fs::write(path, out).map_err(|_| "cannot write nerva.lock".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(toml: &str) -> Result<Option<String>, String> {
        let d = std::env::temp_dir().join(format!("nerva-pin-{}", toml.len()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("nerva.toml"), toml).unwrap();
        let pin = read_pin(&d);
        let _ = std::fs::remove_dir_all(&d);
        pin
    }

    #[test]
    fn read_pin_variants() {
        assert_eq!(pin("[project]\nnerva = \"0.4.2\"\n"), Ok(Some("0.4.2".into())));
        assert_eq!(pin("[package]\nname = \"x\"\n"), Ok(None));
        assert!(pin("[project]\nnerva = \"0.4\"\n").unwrap_err().contains("exact version"));
        assert!(pin("[project]\nnerva = \">=0.4\"\n").is_err());
        assert!(pin("[project]\nnerva = 4\n").is_err());
        assert!(pin("[project\n").unwrap_err().contains("not valid TOML"));
    }

    #[test]
    fn resolution_order() {
        let ins = vec!["7.0.0".to_string(), "8.0.0".to_string()];
        assert_eq!(resolve(Some("8.0.0"), Some("7.0.0"), Some("1.0.0"), &ins, "0.1.0").0, "8.0.0");
        assert_eq!(resolve(None, Some("7.0.0"), Some("1.0.0"), &ins, "0.1.0").0, "7.0.0");
        assert_eq!(resolve(None, Some("off"), Some("1.0.0"), &ins, "0.1.0"), ("1.0.0".into(), true));
        assert_eq!(resolve(None, None, None, &ins, "0.1.0").0, "8.0.0");
        assert_eq!(resolve(None, None, None, &ins, "9.0.0").0, "9.0.0");
        assert_eq!(resolve(None, None, None, &[], "0.1.0").0, "0.1.0");
    }

    #[test]
    fn lock_round_trip() {
        let p = std::env::temp_dir().join("nerva-lock-unit");
        std::fs::write(&p, "# h\n\n[[package]]\nowner = \"a\"\nname = \"b\"\nversion = \"1.0.0\"\nsha256 = \"x\"\n").unwrap();
        set_lock_toolchain(&p, "0.4.2", "t", "aa").unwrap();
        set_lock_toolchain(&p, "0.4.10", "t", "bb").unwrap();
        set_lock_toolchain(&p, "0.4.2", "t", "cc").unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.starts_with("# h\n\n[[package]]\nowner = \"a\""));
        assert_eq!(lock_toolchains(&p), vec![("0.4.2".into(), "t".into(), "cc".into()), ("0.4.10".into(), "t".into(), "bb".into())]);
        assert!(toolchain_tail(&text).starts_with("[[toolchain]]"));
        assert!(triple().is_ok());
        let _ = std::fs::remove_file(&p);
    }
}
