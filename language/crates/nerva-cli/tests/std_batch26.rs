//! RFC-046: `let name: Type = value`, `ListOps.try_fold` and `ListOps.map_with`.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.list
import std.map

class Lab {
  fn step(sum: integer, n: integer) -> Result<integer, text> {
    if n < 0 {
      return Err("negative: " + to_text(n))
    }
    Ok(sum + n)
  }

  fn scaled(k: integer, n: integer) -> integer { k * n }

  fn show(r: Result<integer, text>) -> text {
    match r {
      Ok(n) => "ok:" + to_text(n),
      Err(m) => "err:" + m,
    }
  }

  fn main() needs Console {
    let none: List<integer> = []
    let counts: Map<text, integer> = MapOps.new()
    let scaled = ListOps.map_with([1, 2, 3], 10, Lab.scaled)
    print(Lab.show(ListOps.try_fold([1, 2, 3], 0, Lab.step)) + " " + Lab.show(ListOps.try_fold([1, -2, -3], 0, Lab.step)) + " " + Lab.show(ListOps.try_fold(none, 7, Lab.step)))
    print(to_text(count(scaled)) + " " + to_text(ListOps.get_or(scaled, 2, 0)) + " " + to_text(MapOps.count(MapOps.set(counts, "a", 1))))
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn check(src: &str, tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch26-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = std::env::temp_dir().join("nerva-std-batch26");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "ok:6 err:negative: -2 ok:7\n3 30 1\n", "{out}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_let_annotation_is_checked_against_the_value() {
    let src = "class Lab {\n  fn f() -> integer {\n    let xs: List<integer> = [\"a\"]\n    1\n  }\n}\n";
    assert!(check(src, "let").contains("E0201"));
}

#[test]
fn a_step_that_returns_a_plain_value_is_refused() {
    let src = "import std.list\n\nclass Lab {\n  fn step(a: integer, n: integer) -> integer { a + n }\n\n  fn f() -> integer {\n    let r = ListOps.try_fold([1], 0, Lab.step)\n    1\n  }\n}\n";
    assert!(check(src, "step").contains("E0201"));
}

#[test]
fn a_context_of_the_wrong_type_is_refused() {
    let src = "import std.list\n\nclass Lab {\n  fn scaled(k: integer, n: integer) -> integer { k * n }\n\n  fn f() -> List<integer> { ListOps.map_with([1], \"x\", Lab.scaled) }\n}\n";
    assert!(check(src, "ctx").contains("E0201"));
}
