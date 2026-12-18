//! E0612 (two `main` functions and no `start`: the entry was picked by hash order in a built binary) and
//! E0519 (a package that exports a `usecase` or a `host`, seen from a consumer).
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-entry-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn text(o: &std::process::Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

const MAIN: &str = "class Main {\n  fn main() needs Console { print(\"Main.main\") }\n}\n";
const APP: &str = "class App {\n  fn main() needs Console { print(\"App.main\") }\n}\n";

#[test]
fn two_mains_without_start_is_e0612_and_build_refuses() {
    let d = tmp("two");
    write(&d, "main.nrv", MAIN);
    write(&d, "app.nrv", APP);
    let (p, out) = (d.to_str().unwrap(), d.join("bin"));
    for cmd in ["check", "run"] {
        let o = nerva(&[cmd, p, "--read-only"]);
        assert!(!o.status.success() && text(&o).contains("E0612"), "{cmd}: {}", text(&o));
    }
    let b = nerva(&["build", p, &format!("--out={}", out.display())]);
    assert!(!b.status.success() && text(&b).contains("E0612") && !out.exists());
}

#[test]
fn start_names_the_entry_and_the_binary_always_runs_it() {
    let d = tmp("start");
    write(&d, "main.nrv", MAIN);
    write(&d, "app.nrv", APP);
    write(&d, "composition/boot.nrv", "import app\n\ncomposition Boot {\n  start App.main\n}\n");
    let (p, out) = (d.to_str().unwrap(), d.join("bin"));
    assert_eq!(text(&nerva(&["run", p])), "App.main\n");
    assert!(nerva(&["build", p, &format!("--out={}", out.display())]).status.success());
    // the old failure was a hash-order pick, so one run proves little: repeat it
    for i in 0..20 {
        let o = Command::new(&out).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "App.main\n", "run {i}");
    }
}

#[test]
fn a_package_that_exports_a_usecase_is_e0519_for_its_consumer() {
    let d = tmp("pkg");
    write(&d, "pay/nerva.toml", "[project]\ntype = \"package\"\n\n[package]\nname = \"pay\"\nversion = \"0.1.0\"\n");
    write(&d, "pay/usecase/charge.nrv", "usecase Charge \"Charges\" {\n  fn run(n: integer) -> integer { n }\n}\n");
    write(&d, "app/nerva.toml", "[packages]\npay = \"../pay\"\n");
    write(&d, "app/main.nrv", MAIN);
    let o = nerva(&["check", d.join("app").to_str().unwrap(), "--read-only"]);
    assert!(!o.status.success() && text(&o).contains("E0519"), "{}", text(&o));
    let own = nerva(&["check", d.join("pay").to_str().unwrap(), "--read-only"]);
    assert!(text(&own).contains("E0519"), "{}", text(&own));
}

#[test]
fn a_registry_package_under_nerva_deps_that_ships_a_usecase_is_e0519() {
    let d = tmp("fetched");
    write(&d, "nerva.toml", "[dependencies]\n");
    write(&d, "nerva.lock", "roots = [\"acme.pay@0.1.0\"]\n\n[[package]]\nowner = \"acme\"\nname = \"pay\"\nversion = \"0.1.0\"\nsha256 = \"00\"\ndependencies = []\n");
    write(&d, ".nerva/deps/acme.pay@0.1.0/usecase/charge.nrv", "usecase Charge \"Charges\" {\n  fn run(n: integer) -> integer { n }\n}\n");
    write(&d, "main.nrv", MAIN);
    for cmd in ["check", "run"] {
        let o = nerva(&[cmd, d.to_str().unwrap(), "--read-only"]);
        assert!(!o.status.success() && text(&o).contains("E0519"), "{cmd}: {}", text(&o));
    }
}

mod common;
