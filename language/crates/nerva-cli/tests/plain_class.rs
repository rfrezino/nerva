//! RFC-038 D7: W0711 for a plain class with needs or fields in `usecase/`, `infra/` or `host/`;
//! a pure helper is silent and runs the same in the interpreter and a built binary.
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-plain-class-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("usecase")).unwrap();
    std::fs::create_dir_all(d.join("domain")).unwrap();
    d
}

fn check(d: &Path) -> String {
    let o = nerva(&["check", "--read-only", d.to_str().unwrap()]);
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn a_needs_class_in_usecase_warns_with_the_fix() {
    let d = tmp("warn");
    std::fs::write(d.join("usecase/helper.nrv"), "class Helper {\n  fn say() needs Console { print(\"hi\") }\n}\n").unwrap();
    let out = check(&d);
    assert!(out.contains("W0711"), "{out}");
    assert!(out.contains("remove the needs and fields so it is a pure helper"), "{out}");
}

#[test]
fn a_pure_helper_is_silent_and_runs_the_same_in_both_modes() {
    let d = tmp("pure");
    std::fs::write(d.join("domain/math.nrv"), "class Math {\n  fn twice(n: integer) -> integer { n * 2 }\n}\n").unwrap();
    std::fs::write(d.join("usecase/greet.nrv"), "import domain.math\n\nusecase Greet \"Greets\" {\n  fn run(n: integer) -> integer { Math.twice(n) + 1 }\n}\n").unwrap();
    std::fs::write(d.join("main.nrv"), "import usecase.greet\n\nclass Main {\n  fn main() needs Console { print(to_text(Greet.run(20))) }\n}\n").unwrap();
    assert!(!check(&d).contains("W0711"));
    let ds = d.to_str().unwrap();
    let run = nerva(&["run", ds]);
    let bin = d.join("app-bin");
    assert!(nerva(&["build", ds, &format!("--out={}", bin.display())]).status.success());
    let built = Command::new(&bin).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "41\n");
    assert_eq!(run.stdout, built.stdout);
    assert_eq!(run.status.code(), built.status.code());
}

mod common;
