//! The Rust toolchain `nerva build --transpile` compiles with (RFC-014). Nerva finds `cargo` (`NERVA_CARGO`, then PATH, then
//! `~/.nerva/rust/cargo/bin/cargo`); when there is none it asks before downloading anything and installs only under
//! `~/.nerva/rust/` (never PATH or shell files). The download is `rustup-init` from static.rust-lang.org, checked
//! against its published sha256 before it runs.
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const DIST: &str = "https://static.rust-lang.org/rustup/dist";

/// `cargo` by the preference order; `env` is `NERVA_CARGO`, `path` is `PATH`, `home` is `~/.nerva`.
pub(crate) fn find_cargo(env: Option<OsString>, path: Option<OsString>, home: Option<&Path>) -> Option<PathBuf> {
    let file = |p: &Path| p.is_file().then(|| p.to_path_buf());
    env.filter(|e| !e.is_empty()).and_then(|e| file(Path::new(&e)))
        .or_else(|| path.and_then(|p| std::env::split_paths(&p).find_map(|d| file(&d.join("cargo")))))
        .or_else(|| home.and_then(|h| file(&local_cargo(h))))
}

fn local_cargo(home: &Path) -> PathBuf {
    home.join("rust").join("cargo").join("bin").join("cargo")
}

/// `rustc --version` of the toolchain next to `cargo` (or on PATH); None when it cannot be run.
pub(crate) fn rustc_version(cargo: &Path) -> Option<String> {
    let sibling = cargo.with_file_name("rustc");
    let rustc = if sibling.is_file() { sibling } else { PathBuf::from("rustc") };
    let out = Command::new(rustc).arg("--version").output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The rustup target for this machine.
pub(crate) fn rust_triple(os: &str, arch: &str) -> Result<String, String> {
    let arch = match arch {
        a @ ("aarch64" | "x86_64") => a,
        _ => return Err(format!("no Rust installer for {arch}; install Rust yourself or set NERVA_CARGO")),
    };
    match os {
        "macos" => Ok(format!("{arch}-apple-darwin")),
        "linux" => Ok(format!("{arch}-unknown-linux-gnu")),
        _ => Err(format!("no Rust installer for {os}; install Rust yourself or set NERVA_CARGO")),
    }
}

/// `published` is the text of the `.sha256` file (`<hex>  <name>` or just `<hex>`).
pub(crate) fn check_sha256(body: &[u8], published: &str) -> Result<(), String> {
    let want = published.split_whitespace().next().unwrap_or("").to_lowercase();
    let got = hex::encode(Sha256::digest(body));
    if want == got { Ok(()) } else { Err(format!("the installer does not match its published sha256 (published {want}, downloaded {got}); nothing was run")) }
}

/// `y`/`yes` (any case) is a yes; anything else, including an empty line or end of input, is a no.
pub(crate) fn said_yes(line: &str) -> bool {
    matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let resp = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(300)).build().get(url).call().map_err(|e| format!("cannot download {url}: {e}"))?;
    let mut body = vec![];
    resp.into_reader().take(200_000_000).read_to_end(&mut body).map_err(|e| format!("cannot download {url}: {e}"))?;
    Ok(body)
}

/// Downloads `rustup-init`, verifies it, and runs it with every path under `<home>/rust`. Returns the new `cargo`.
fn install(home: &Path, triple: &str) -> Result<PathBuf, String> {
    let url = format!("{DIST}/{triple}/rustup-init");
    eprintln!("nerva: downloading {url}");
    let body = fetch(&url)?;
    check_sha256(&body, &String::from_utf8_lossy(&fetch(&format!("{url}.sha256"))?))?;
    let root = home.join("rust");
    std::fs::create_dir_all(&root).map_err(|e| format!("cannot create {}: {e}", root.display()))?;
    let init = root.join("rustup-init");
    std::fs::write(&init, &body).map_err(|e| format!("cannot write {}: {e}", init.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&init, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    eprintln!("nerva: installing Rust under {} (PATH and shell files are not touched)", root.display());
    let status = Command::new(&init)
        .env("RUSTUP_HOME", root.join("rustup"))
        .env("CARGO_HOME", root.join("cargo"))
        .args(["-y", "--profile", "minimal", "--no-modify-path", "--default-toolchain", "stable"])
        .status()
        .map_err(|e| format!("cannot run {}: {e}", init.display()))?;
    let _ = std::fs::remove_file(&init);
    let cargo = local_cargo(home);
    if status.success() && cargo.is_file() { Ok(cargo) } else { Err(format!("the Rust installer failed ({status}); {} may hold a partial install", root.display())) }
}

/// `cargo` ready to run: its own directory first on PATH (so it finds its `rustc`), and the local install's homes when it is one.
pub(crate) fn command(cargo: &Path) -> Command {
    let mut c = Command::new(cargo);
    if let Some(dir) = cargo.parent() {
        let path = std::env::var_os("PATH").unwrap_or_default();
        if let Ok(p) = std::env::join_paths(std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&path))) {
            c.env("PATH", p);
        }
    }
    if let Some(root) = crate::toolchain::home().map(|h| h.join("rust")).filter(|r| cargo.starts_with(r)) {
        c.env("RUSTUP_HOME", root.join("rustup")).env("CARGO_HOME", root.join("cargo"));
    }
    c
}

/// What to tell a user who has no Rust and cannot be asked.
const MANUAL: &str = "install Rust (https://rustup.rs) or point NERVA_CARGO at a cargo binary, then run the command again";

/// A `cargo` to build with, or the exit code to stop with (the reason is already printed). Asks only on a terminal, and
/// downloads only after a yes.
pub(crate) fn ensure_cargo() -> Result<PathBuf, i32> {
    let home = crate::toolchain::home();
    if let Some(c) = find_cargo(std::env::var_os("NERVA_CARGO"), std::env::var_os("PATH"), home.as_deref()) {
        return Ok(c);
    }
    let Some(home) = home else {
        eprintln!("nerva build --transpile needs cargo and found none, and there is no home directory (set NERVA_HOME): {MANUAL}");
        return Err(2);
    };
    let triple = match rust_triple(std::env::consts::OS, std::env::consts::ARCH) {
        Ok(t) => t,
        Err(m) => {
            eprintln!("nerva build --transpile needs cargo and found none: {m}");
            return Err(2);
        }
    };
    if !std::io::stdin().is_terminal() {
        eprintln!("nerva build --transpile needs cargo and found none. Nothing was downloaded (no terminal to ask on): {MANUAL}");
        return Err(2);
    }
    eprintln!("nerva build --transpile compiles generated Rust and found no cargo.");
    eprintln!("It can download the Rust installer from {DIST}/{triple}/rustup-init,");
    eprintln!("check it against its published sha256, and install a minimal stable toolchain under {}.", home.join("rust").display());
    eprintln!("Your PATH and shell files are not changed. The download size is not checked before you answer.");
    eprint!("Download and install Rust there? [y/N] ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    if !said_yes(&line) {
        eprintln!("Nothing was downloaded: {MANUAL}");
        return Err(2);
    }
    install(&home, &triple).map_err(|m| {
        eprintln!("nerva: {m}");
        1
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nerva-rt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn cargo_is_found_in_preference_order() {
        let d = temp("find");
        let (a, b, h) = (d.join("a"), d.join("b"), d.join("home"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::create_dir_all(local_cargo(&h).parent().unwrap()).unwrap();
        for f in [a.join("cargo"), b.join("cargo"), local_cargo(&h), d.join("mine")] {
            std::fs::write(f, "").unwrap();
        }
        let path = std::env::join_paths([&a, &b]).unwrap();
        assert_eq!(find_cargo(Some(d.join("mine").into()), Some(path.clone()), Some(&h)), Some(d.join("mine")));
        assert_eq!(find_cargo(None, Some(path.clone()), Some(&h)), Some(a.join("cargo")));
        assert_eq!(find_cargo(Some("".into()), Some(std::env::join_paths([&b]).unwrap()), Some(&h)), Some(b.join("cargo")));
        assert_eq!(find_cargo(None, Some("".into()), Some(&h)), Some(local_cargo(&h)));
        assert_eq!(find_cargo(Some(d.join("missing").into()), None, None), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn triples() {
        assert_eq!(rust_triple("macos", "aarch64").unwrap(), "aarch64-apple-darwin");
        assert_eq!(rust_triple("linux", "x86_64").unwrap(), "x86_64-unknown-linux-gnu");
        assert!(rust_triple("windows", "x86_64").is_err() && rust_triple("linux", "riscv64").is_err());
    }

    #[test]
    fn checksum_compare() {
        // sha256("abc"), the FIPS 180 test vector
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(check_sha256(b"abc", abc).is_ok());
        assert!(check_sha256(b"abc", &format!("{}  rustup-init\n", abc.to_uppercase())).is_ok());
        assert!(check_sha256(b"abd", abc).unwrap_err().contains("nothing was run"));
        assert!(check_sha256(b"abc", "").is_err());
    }

    #[test]
    fn only_yes_is_yes() {
        assert!(said_yes("y\n") && said_yes(" YES ") && !said_yes("\n") && !said_yes("n") && !said_yes(""));
    }
}
