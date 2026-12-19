use std::path::PathBuf;
use std::process::{Command, Output};

fn project(name: &str, manifest: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-ptype-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for (p, c) in files.iter().chain([("nerva.toml", manifest)].iter()) {
        let f = d.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, c).unwrap();
    }
    d
}

fn nerva(args: &[&str], dir: &PathBuf) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(dir).output().unwrap()
}

const HOST: (&str, &str) = ("host/serve.nrv", "host Serve \"Serves\" {\n  fn run() needs Console { print(\"up\") }\n}\n");
const PKG: &str = "[package]\nname = \"pay\"\nversion = \"0.1.0\"\n";

#[test]
fn a_blueprint_may_carry_a_host_but_a_package_may_not() {
    let bp = project("bp", &format!("[project]\ntype = \"blueprint\"\n\n{PKG}"), &[HOST]);
    assert!(!String::from_utf8_lossy(&nerva(&["check", "--read-only"], &bp).stderr).contains("E0519"));
    let pk = project("pk", &format!("[project]\ntype = \"package\"\n\n{PKG}"), &[HOST]);
    assert!(String::from_utf8_lossy(&nerva(&["check", "--read-only"], &pk).stderr).contains("E0519"));
}

#[test]
fn kind_is_gone_and_a_package_needs_a_type() {
    for (n, m, want) in [("kind", format!("{PKG}kind = \"package\"\n"), "[project] type"), ("none", PKG.to_string(), "needs `[project] type`"), ("bad", format!("[project]\ntype = \"lib\"\n\n{PKG}"), "type must be")] {
        let d = project(n, &m, &[]);
        let o = nerva(&["package"], &d);
        assert!(!o.status.success(), "{n}");
        assert!(String::from_utf8_lossy(&o.stderr).contains(want), "{n}: {}", String::from_utf8_lossy(&o.stderr));
    }
}

#[test]
fn an_app_cannot_be_packaged() {
    let d = project("app", "[project]\ntype = \"app\"\n", &[]);
    let o = nerva(&["package"], &d);
    assert!(String::from_utf8_lossy(&o.stderr).contains("contract, package or blueprint"));
}

#[test]
fn a_blueprint_packages_without_a_flag() {
    let d = project("flag", &format!("[project]\ntype = \"blueprint\"\n\n{PKG}"), &[("domain/p.nrv", "type Cents = integer\n"), ("GUIDANCE.md", "Uses nothing special.\n"), ("ARCHITECTURE.md", "## Context\n## Decisions\n## Layers\n## Parts\n## You own / the blueprint owns\n## Extension points\n## Operations\n## Replacing a part\n")]);
    assert!(nerva(&["blueprint", "explain", "--write"], &d).status.success());
    let o = nerva(&["package", "--body"], &d);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!String::from_utf8_lossy(&o.stdout).contains("\"blueprint\""));
}
