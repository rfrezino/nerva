//! `nerva build --transpile` looks for cargo before anything else (RFC-014). No test here downloads anything.
use std::path::Path;
use std::process::{Command, Stdio};

fn app(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-pre-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn main() needs Console { print(\"hi\") }\n}\n").unwrap();
    dir
}

fn transpile(dir: &Path, home: &Path, cargo: Option<&Path>, path: &str) -> std::process::Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_nerva"));
    c.arg("build").arg(dir).arg("--transpile").env("NERVA_HOME", home).env("PATH", path).env_remove("NERVA_CARGO").stdin(Stdio::null());
    if let Some(p) = cargo {
        c.env("NERVA_CARGO", p);
    }
    c.output().unwrap()
}

#[test]
fn no_cargo_and_no_terminal_exits_2_and_creates_nothing() {
    let (dir, home) = (app("none"), std::env::temp_dir().join(format!("nerva-pre-home-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&home);
    let o = transpile(&dir, &home, None, "");
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("Nothing was downloaded") && err.contains("NERVA_CARGO"), "{err}");
    assert!(!home.exists(), "no directory may be created");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cargo_from_nerva_cargo_is_used() {
    let (dir, home) = (app("env"), std::env::temp_dir().join(format!("nerva-pre-home2-{}", std::process::id())));
    let fake = dir.join("cargo");
    std::fs::write(&fake, "").unwrap();
    let o = transpile(&dir, &home, Some(&fake), "");
    let err = String::from_utf8_lossy(&o.stderr);
    // the fake is an empty file, so running it fails: what matters is that it was the one chosen
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(err.contains(&format!("cargo: {}", fake.display())) && err.contains("cannot run cargo"), "{err}");
    assert!(!home.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
