//! RFC-043 batch 24: `ListOps.get_or`, `get` without the `Option`.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.list

class Lab {
  fn main() needs Console {
    let xs = [10, 20, 30]
    print(to_text(ListOps.get_or(xs, 1, 0)) + " " + to_text(ListOps.get_or(xs, 3, -1)) + " " + to_text(ListOps.get_or(xs, -1, -2)) + " " + ListOps.get_or(["a"], 0, "z") + ListOps.get_or([], 0, "z"))
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = std::env::temp_dir().join("nerva-std-batch24");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "20 -1 -2 az\n", "{out}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_wrong_default_is_refused() {
    let dir = std::env::temp_dir().join("nerva-std-batch24-bad");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "import std.list\n\nclass Lab {\n  fn f(xs: List<integer>) -> integer {\n    ListOps.get_or(xs, 0, \"x\")\n  }\n}\n").unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(String::from_utf8_lossy(&o.stdout).contains("E0201"));
}
