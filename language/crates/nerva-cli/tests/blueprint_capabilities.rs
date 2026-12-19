//! The capability blueprints of `registry_items/blueprints` (RFC-055): each checks and tests alone, they are adopted together
//! into one app, and the thin `simple_api_backend_pg` brings the same three through `includes`.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../registry_items/blueprints")
}

fn nerva(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).env_remove("NERVA_TOKEN").output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn bp(name: &str) -> String {
    root().join(name).to_string_lossy().into_owned()
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-capabilities-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn read(app: &Path, f: &str) -> String {
    std::fs::read_to_string(app.join(f)).unwrap_or_else(|_| panic!("{f} is missing"))
}

#[test]
fn each_capability_blueprint_describes_checks_and_packages_alone() {
    for name in ["api_shell", "postgres_storage", "google_identity", "simple_api_backend_pg"] {
        let d = bp(name);
        let o = nerva(&["check", "--read-only", &d]);
        assert!(o.status.success(), "{name}: {}", err(&o));
        let o = nerva(&["test", &d]);
        assert!(o.status.success(), "{name}: {}{}", out(&o), err(&o));
        let envelope: serde_json::Value = serde_json::from_str(&out(&nerva(&["blueprint", "explain", &d, "--format=json"]))).unwrap();
        let shipped: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root().join(name).join("BLUEPRINT.json")).unwrap()).unwrap();
        assert_eq!(envelope["result"], shipped, "{name}: run `nerva blueprint explain {d} --write`");
        let o = nerva(&["package", &d, "--body"]);
        assert!(o.status.success(), "{name}: {}", err(&o));
    }
}

#[test]
fn the_three_are_adopted_into_one_app_and_the_thin_one_brings_the_same() {
    let app = scratch("three");
    let a = app.to_str().unwrap();
    let o = nerva(&["new", a, "--from", &bp("api_shell"), "--from", &bp("postgres_storage"), "--from", &bp("google_identity")]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let m = read(&app, "nerva.toml");
    for n in ["api_shell", "postgres_storage", "google_identity"] {
        assert!(m.contains(&format!("{n} = \"local.{n}@0.1.0\"")), "{n}\n{m}");
    }
    assert_eq!(read(&app, "nerva.lock").matches("[[blueprint]]").count(), 3);
    let comp = read(&app, "composition/main.nrv");
    for c in ["bind HttpConfig to AppHttpConfig", "bind PostgresClient to LibPq", "bind IdentityVerifier to GoogleIdTokens", "start Server"] {
        assert!(comp.contains(c), "{c}\n{comp}");
    }
    // only the shell's contract slot is open: its route table was copied with `fills`
    let o = nerva(&["check", "--read-only", a]);
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    let codes: Vec<&str> = e.lines().filter_map(|l| l.split("error[").nth(1)).filter_map(|r| r.split(']').next()).collect();
    assert!(!codes.is_empty() && codes.iter().all(|c| *c == "E0622"), "{e}");
    let o = nerva(&["blueprint", "fill", "api_shell.app_local_user", a]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let o = nerva(&["check", "--read-only", a]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let arch = read(&app, "ARCHITECTURE.md");
    assert!(arch.contains("<!-- nerva:blueprint api_shell begin -->") && arch.contains("<!-- nerva:blueprint postgres_storage begin -->") && arch.contains("PG_HOST"), "{arch}");

    // the thin blueprint adopts the same three through `includes`, and itself
    let app2 = scratch("thin");
    let o = nerva(&["new", app2.to_str().unwrap(), "--from", &bp("simple_api_backend_pg")]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let m2 = read(&app2, "nerva.toml");
    for n in ["api_shell", "postgres_storage", "google_identity", "simple_api_backend_pg"] {
        assert!(m2.contains(&format!("{n} = ")), "{n}\n{m2}");
    }
    assert_eq!(read(&app2, "composition/main.nrv"), comp);
}
