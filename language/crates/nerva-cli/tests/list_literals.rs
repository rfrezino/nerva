//! List literals: `[]`, `[a, b]`; type checks, and interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.text

type Row { id: integer }

class Rows {
  fn none() -> List<Row> { [] }
  fn three() -> List<Row> { [Row(1), Row(2), Row(3),] }
  fn grow() -> List<Row> {
    let xs = []
    append(xs, Row(9))
  }
}

class Main {
  fn main() needs Console {
    print(to_text(count(Rows.none())))
    print(to_text(count(Rows.three())))
    print(to_text(count(Rows.grow())))
    print(TextOps.join(["a", "b"], "-"))
  }
}
"#;
const TESTS: &str = r#"import main

test for Rows {
  test "literals" {
    assert Rows.none() == []
    assert get(Rows.three(), 2) == Some(Row(3))
    assert Rows.grow() == [Row(9)]
  }
}
"#;

fn project(tag: &str, main: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-list-literals-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), main).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn literals_run_test_and_build_alike() {
    let dir = project("run", MAIN);
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(run, "0\n3\n1\na-b\n");
    let text = out(Command::new(BIN).arg("test").arg(&dir));
    assert!(text.ends_with("1 passed, 0 failed\n"), "{text}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

fn check_json(tag: &str, body: &str) -> String {
    let dir = project(tag, &format!("type Row {{ id: integer }}\nclass Main {{\n  {body}\n}}\n"));
    std::fs::remove_dir_all(dir.join("tests")).unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_mixed_literal_is_e0201_and_empty_fits_any_list() {
    let bad = check_json("mixed", "fn f() -> List<integer> { [1, \"a\"] }");
    assert!(bad.contains("E0201"), "{bad}");
    let wrong = check_json("wrong", "fn f() -> List<text> { [1] }");
    assert!(wrong.contains("E0201"), "{wrong}");
    let ok = check_json("ok", "fn f() -> List<Row> { [] }\n  fn g(xs: List<Row>) -> integer { count(xs) }\n  fn h() -> integer { Main.g([]) }");
    assert!(!ok.contains("\"E01") && !ok.contains("\"E02"), "{ok}"); // E0901 (format order) is not the point
}
