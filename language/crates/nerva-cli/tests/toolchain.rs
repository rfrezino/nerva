//! The toolchain pin and launcher (RFC-019) against a local-directory source. Unix only: toolchains are shell scripts.
#![cfg(unix)]
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

fn triple() -> String {
    let os = if cfg!(target_os = "macos") { "apple-darwin" } else { "unknown-linux-gnu" };
    format!("{}-{os}", std::env::consts::ARCH)
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-tc-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn project(dir: &Path, name: &str, pin: Option<&str>) -> PathBuf {
    let p = dir.join(name);
    std::fs::create_dir_all(&p).unwrap();
    let pin = pin.map(|v| format!("nerva = \"{v}\"\n")).unwrap_or_default();
    std::fs::write(p.join("nerva.toml"), format!("[project]\ntype = \"package\"\n{pin}\n[package]\nname = \"x\"\nversion = \"1.0.0\"\n")).unwrap();
    p
}

fn targz(version: &str, body: &[u8]) -> Vec<u8> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(vec![], flate2::Compression::default()));
    let mut h = tar::Header::new_gnu();
    h.set_size(body.len() as u64);
    h.set_mode(0o755);
    h.set_path(format!("nerva-{version}-{}/nerva", triple())).unwrap();
    h.set_cksum();
    tar.append(&h, body).unwrap();
    tar.into_inner().unwrap().finish().unwrap()
}

/// Puts `body` in the source directory as toolchain `version`; returns the archive's sha256.
fn publish(source: &Path, version: &str, body: &[u8], sha_override: Option<&str>) -> String {
    let d = source.join(triple()).join(version);
    std::fs::create_dir_all(&d).unwrap();
    let bytes = targz(version, body);
    let sha = hex::encode(Sha256::digest(&bytes));
    std::fs::write(d.join("nerva.tar.gz"), bytes).unwrap();
    std::fs::write(d.join("nerva.tar.gz.sha256"), sha_override.unwrap_or(&sha)).unwrap();
    sha
}

fn fake(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho \"fake {version} $@\"\n").into_bytes()
}

fn nerva(cwd: &Path, home: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(BIN);
    c.args(args).current_dir(cwd).env("NERVA_HOME", home).env_remove("NERVA_TOOLCHAIN").env_remove("NERVA_TOOLCHAIN_ACTIVE").env_remove("NERVA_TOOLCHAIN_REGISTRY").env_remove("CI");
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

#[test]
fn version_flag_and_pin_check() {
    let d = tmp("pin");
    let home = d.join("home");
    assert_eq!(out(&nerva(&d, &home, &["--version"], &[])), "nerva 0.1.0");
    let bad = project(&d, "bad", Some("9.9.9"));
    // the check at the path argument (cwd has no pin, so the launcher stays in-process)
    let o = nerva(&d, &home, &["check", bad.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("9.9.9") && err(&o).contains("0.1.0"), "{}", err(&o));
    let ok = project(&d, "ok", Some("0.1.0"));
    assert!(nerva(&d, &home, &["check", ok.to_str().unwrap()], &[]).status.success());
    let inv = project(&d, "inv", Some("0.1"));
    let o = nerva(&d, &home, &["check", inv.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("exact version"));
}

#[test]
fn projects_use_their_own_toolchain_and_order() {
    let d = tmp("order");
    let (home, src) = (d.join("home"), d.join("src"));
    publish(&src, "7.0.0", &fake("7.0.0"), None);
    publish(&src, "8.0.0", &fake("8.0.0"), None);
    let (a, b) = (project(&d, "a", Some("7.0.0")), project(&d, "b", Some("8.0.0")));
    let env = [("NERVA_TOOLCHAIN_REGISTRY", src.to_str().unwrap())];
    let o = nerva(&a, &home, &["x"], &env);
    assert_eq!(out(&o), "fake 7.0.0 x");
    assert!(err(&o).contains("installing toolchain 7.0.0"), "{}", err(&o));
    assert_eq!(out(&nerva(&b, &home, &["x"], &env)), "fake 8.0.0 x");
    let list = out(&nerva(&a, &home, &["toolchain", "list"], &[]));
    assert_eq!(list, "7.0.0 (pinned)\n8.0.0");
    // +version beats NERVA_TOOLCHAIN beats the pin; `+v` is not forwarded
    assert_eq!(out(&nerva(&a, &home, &["+8.0.0", "y"], &[("NERVA_TOOLCHAIN", "7.0.0")])), "fake 8.0.0 y");
    assert_eq!(out(&nerva(&b, &home, &["y"], &[("NERVA_TOOLCHAIN", "7.0.0")])), "fake 7.0.0 y");
    // no pin: newest installed
    let none = project(&d, "none", None);
    assert_eq!(out(&nerva(&none, &home, &["y"], &[])), "fake 8.0.0 y");
}

#[test]
fn install_once_and_record_lock() {
    let d = tmp("lock");
    let (home, src) = (d.join("home"), d.join("src"));
    let sha = publish(&src, "7.0.0", &fake("7.0.0"), None);
    let p = project(&d, "p", Some("7.0.0"));
    let env = [("NERVA_TOOLCHAIN_REGISTRY", src.to_str().unwrap())];
    assert!(err(&nerva(&p, &home, &["x"], &env)).contains("installing"));
    let lock = std::fs::read_to_string(p.join("nerva.lock")).unwrap();
    assert!(lock.contains("[[toolchain]]") && lock.contains(&sha) && lock.contains("version = \"7.0.0\""), "{lock}");
    assert!(!err(&nerva(&p, &home, &["x"], &env)).contains("installing"));
    // a lock that disagrees with the cached toolchain is a hard error
    std::fs::write(p.join("nerva.lock"), lock.replace(&sha, "00")).unwrap();
    let o = nerva(&p, &home, &["x"], &env);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("does not match nerva.lock"), "{}", err(&o));
}

#[test]
fn tampered_and_changed_sources_are_refused() {
    let d = tmp("tamper");
    let (home, src) = (d.join("home"), d.join("src"));
    publish(&src, "7.0.0", &fake("7.0.0"), Some("abcd"));
    let sha = publish(&src, "8.0.0", &fake("8.0.0"), None);
    let env = [("NERVA_TOOLCHAIN_REGISTRY", src.to_str().unwrap())];
    let a = project(&d, "a", Some("7.0.0"));
    let o = nerva(&a, &home, &["x"], &env);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("does not match its sha256"), "{}", err(&o));
    let b = project(&d, "b", Some("8.0.0"));
    std::fs::write(b.join("nerva.lock"), format!("# h\n\n[[toolchain]]\nversion = \"8.0.0\"\ntarget = \"{}\"\nsha256 = \"11{}\"\n", triple(), &sha[2..])).unwrap();
    let o = nerva(&b, &home, &["x"], &env);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("changed at its source"), "{}", err(&o));
    let left: Vec<String> = std::fs::read_dir(home.join("toolchains")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(!left.iter().any(|n| n == "7.0.0" || n == "8.0.0" || n.contains("staging")), "{left:?}");
}

#[test]
fn ci_and_off_never_touch_the_source() {
    let d = tmp("ci");
    let home = d.join("home");
    let p = project(&d, "p", Some("7.0.0"));
    for flag in [("CI", "true"), ("NERVA_TOOLCHAIN", "off")] {
        let o = nerva(&p, &home, &["x"], &[flag, ("NERVA_TOOLCHAIN_REGISTRY", "/nonexistent/path")]);
        assert_eq!(o.status.code(), Some(1));
        assert!(err(&o).contains("nerva toolchain fetch") && !err(&o).contains("installing"), "{}", err(&o));
    }
}

#[test]
fn staging_leftover_is_ignored_and_fetch_works() {
    let d = tmp("stage");
    let (home, src) = (d.join("home"), d.join("src"));
    publish(&src, "7.0.0", &fake("7.0.0"), None);
    std::fs::create_dir_all(home.join("toolchains/.7.0.0.staging-1")).unwrap();
    std::fs::write(home.join("toolchains/.7.0.0.staging-1/nerva"), "junk").unwrap();
    let p = project(&d, "p", Some("7.0.0"));
    assert_eq!(out(&nerva(&p, &home, &["toolchain", "list"], &[])), "");
    let o = nerva(&p, &home, &["toolchain", "fetch"], &[("NERVA_TOOLCHAIN_REGISTRY", src.to_str().unwrap()), ("CI", "true")]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), "toolchain 7.0.0 installed");
    assert_eq!(out(&nerva(&p, &home, &["toolchain", "list"], &[])), "7.0.0 (pinned)");
}

#[test]
fn concurrent_launches_install_once() {
    let d = tmp("conc");
    let (home, src) = (d.join("home"), d.join("src"));
    publish(&src, "7.0.0", &fake("7.0.0"), None);
    let p = project(&d, "p", Some("7.0.0"));
    let outs: Vec<Output> = (0..4)
        .map(|_| {
            let (p, home, src) = (p.clone(), home.clone(), src.clone());
            std::thread::spawn(move || nerva(&p, &home, &["x"], &[("NERVA_TOOLCHAIN_REGISTRY", src.to_str().unwrap())]))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert!(outs.iter().all(|o| out(o) == "fake 7.0.0 x"));
    assert_eq!(outs.iter().filter(|o| err(o).contains("installing")).count(), 1);
}

#[test]
fn fetch_keeps_toolchain_entries() {
    let d = tmp("keep");
    let p = project(&d, "p", None);
    let entry = format!("[[toolchain]]\nversion = \"7.0.0\"\ntarget = \"{}\"\nsha256 = \"ab\"\n", triple());
    std::fs::write(p.join("nerva.lock"), format!("# Written by `nerva fetch`. Do not edit.\n\n{entry}")).unwrap();
    let o = nerva(&d, &d.join("home"), &["fetch", p.to_str().unwrap()], &[]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(std::fs::read_to_string(p.join("nerva.lock")).unwrap().contains(&entry));
}

#[test]
fn launcher_parity_with_the_real_binary() {
    let d = tmp("parity");
    let (home, src) = (d.join("home"), d.join("src"));
    publish(&src, "0.0.1", &std::fs::read(BIN).unwrap(), None);
    let words = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/words");
    // a copy of the example pinned to 0.0.1
    let p = d.join("words");
    copy_dir(&words, &p);
    let m = std::fs::read_to_string(p.join("nerva.toml")).unwrap_or_default();
    std::fs::write(p.join("nerva.toml"), format!("[project]\nnerva = \"0.0.1\"\n\n{m}")).unwrap();
    let env = [("NERVA_TOOLCHAIN_REGISTRY", src.to_str().unwrap())];
    let direct = nerva(&words, &home, &["run", "."], &[]);
    let launched = nerva(&p, &home, &["run", "."], &env);
    assert!(direct.status.success() && launched.status.success(), "{} {}", err(&direct), err(&launched));
    assert_eq!(out(&direct), out(&launched));
    let exe = d.join("w");
    let b = nerva(&p, &home, &["build", ".", &format!("--out={}", exe.display())], &env);
    assert!(b.status.success(), "{}", err(&b));
    let built = Command::new(&exe).env_remove("HOME").env_remove("NERVA_HOME").output().unwrap();
    assert_eq!(out(&built), out(&direct));
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let t = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

mod common;
