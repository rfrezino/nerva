//! RFC-035 D9: every writer of `.nrv` text leaves class functions public, protected, private, alphabetical,
//! and `protected` behaves like `private` until a class has a child. Run and a built binary agree.
use std::path::PathBuf;
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-order-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const SCRAMBLED: &str = "class Main {\n  private fn z() -> integer { 1 }\n\n  fn run() -> integer { Main.mid() + Main.z() }\n\n  protected fn mid() -> integer { 2 }\n\n  fn alpha() -> integer { 0 }\n}\n";
const CANON: &str = "class Main {\n  fn alpha() -> integer { 0 }\n\n  fn run() -> integer { Main.mid() + Main.z() }\n\n  protected fn mid() -> integer { 2 }\n\n  private fn z() -> integer { 1 }\n}\n";

fn scrambled(name: &str) -> (PathBuf, PathBuf) {
    let d = tmp(name);
    let f = d.join("main.nrv");
    std::fs::write(&f, SCRAMBLED).unwrap();
    (d, f)
}

#[test]
fn check_and_build_write_the_canonical_order() {
    let (d, f) = scrambled("format");
    assert!(nerva(&["check", d.to_str().unwrap()]).status.success());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), CANON);
    assert!(nerva(&["check", "--read-only", d.to_str().unwrap()]).status.success());

    let (d, f) = scrambled("check");
    assert!(nerva(&["check", d.to_str().unwrap()]).status.success());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), CANON);

    let (d, f) = scrambled("build");
    let out = d.join("app");
    assert!(nerva(&["build", d.to_str().unwrap(), &format!("--out={}", out.display())]).status.success());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), CANON);
}

#[test]
fn rename_keeps_the_order_canonical() {
    let d = tmp("rename");
    std::fs::write(d.join("main.nrv"), CANON).unwrap();
    // `alpha` moves from first to after `run`; `mid` is protected and renamed like any function
    let p = d.to_str().unwrap();
    assert!(nerva(&["rename", p, "Main.alpha", "zeta"]).status.success());
    assert!(nerva(&["check", "--read-only", p]).status.success());
    assert!(nerva(&["rename", p, "Main.mid", "center"]).status.success());
    let text = std::fs::read_to_string(d.join("main.nrv")).unwrap();
    assert!(text.contains("protected fn center()") && text.contains("Main.center()"), "{text}");
    assert!(nerva(&["check", "--read-only", p]).status.success(), "{text}");
}

#[test]
fn new_writes_canonical_text() {
    let d = tmp("new").join("proj");
    assert!(nerva(&["new", d.to_str().unwrap()]).status.success());
    assert!(nerva(&["check", "--read-only", d.to_str().unwrap()]).status.success());
}

#[test]
fn protected_runs_the_same_in_the_interpreter_and_a_binary() {
    let d = tmp("modes");
    let src = "class Main {\n  fn main() -> unit needs Console { print(to_text(Main.sum())) }\n\n  protected fn mid() -> integer { 2 }\n\n  private fn z() -> integer { 1 }\n\n  fn sum() -> integer { Main.mid() + Main.z() }\n}\n";
    std::fs::write(d.join("main.nrv"), src).unwrap();
    let run = nerva(&["run", d.to_str().unwrap()]);
    let out = d.join("app");
    assert!(nerva(&["build", d.to_str().unwrap(), &format!("--out={}", out.display())]).status.success());
    let built = Command::new(&out).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "3\n", "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(run.stdout, built.stdout);
}
