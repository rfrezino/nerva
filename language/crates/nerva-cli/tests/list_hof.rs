//! `map`, `filter`, `all`, `any` take a function name; interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.text

class Words {
  fn upper(s: text) -> text { TextOps.upper(s) }
  fn long(s: text) -> bool { length(s) > 3 }
  fn boom(s: text) -> bool { if s == "boom" { Words.explode(0) } else { true } }
  fn explode(n: integer) -> bool { Words.explode(n - 1) }
  fn parse(s: text) -> Result<integer, text> {
    match to_integer(s) { Some(n) => Ok(n), None => Err("bad: " + s) }
  }
  fn twice(s: text) -> text { s + s }
  fn deep(s: text) -> text { if length(s) > 5 { s } else { Words.deep(s + "x") } }
  fn show(xs: List<text>) -> text { TextOps.join(xs, ",") }
}

class Main {
  fn main() needs Console {
    let xs = TextOps.words("ab cdef gh ijklm")
    print(Words.show(map(xs, Words.upper)))
    print(Words.show(filter(xs, Words.long)))
    print(Words.show(map(xs, Words.deep)))
    print(to_text(count(map(TextOps.words("1 x 3"), Words.parse))))
    print(if all(xs, Words.long) { "all" } else { "not all" })
    print(if any(xs, Words.long) { "any" } else { "none" })
  }
}
"#;
const TESTS: &str = r#"import main
import std.text

test for Words {
  test "map filter all any" {
    let xs = TextOps.words("ab cdef gh")
    assert Words.show(map(xs, Words.twice)) == "abab,cdefcdef,ghgh"
    assert Words.show(filter(xs, Words.long)) == "cdef"
    assert !all(xs, Words.long)
    assert any(xs, Words.long)
    assert count(map(TextOps.words(""), Words.twice)) == 0
    assert !any(TextOps.words(""), Words.long)
    assert all(TextOps.words(""), Words.long)
  }

  test "any and all stop at the deciding element" {
    assert any(TextOps.words("x yyyy boom"), Words.long)
    assert !all(TextOps.words("x boom"), Words.long)
  }

  test "a Result callback gives a list of Results" {
    let rs = map(TextOps.words("1 x"), Words.parse)
    assert get(rs, 0) == Some(Ok(1))
    assert get(rs, 1) == Some(Err("bad: x"))
  }

  test "a recursive callback" {
    assert Words.show(map(TextOps.words("a bb"), Words.deep)) == "axxxxx,bbxxxx"
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-list-hof-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn list_functions_take_a_function_name() {
    let dir = project("test");
    let text = out(Command::new(BIN).arg("test").arg(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.ends_with("4 passed, 0 failed\n"), "{text}");
}

#[test]
fn built_binary_prints_what_run_prints() {
    let dir = project("build");
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    assert!(run.starts_with("AB,CDEF,GH,IJKLM\ncdef,ijklm\n"), "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn graph_draws_a_calls_edge_to_the_named_function() {
    let dir = project("graph");
    let g = out(Command::new(BIN).arg("graph").arg(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(g.contains("fn:Words.upper"), "{g}");
    let compact: String = g.split_whitespace().collect();
    assert!(compact.contains(r#"{"from":"fn:Main.main","kind":"calls","to":"fn:Words.upper"}"#), "{g}");
}

const FOLD: &str = r#"class Agg {
  fn add(acc: integer, x: integer) -> integer { acc + x }
  fn cat(acc: text, x: integer) -> text { acc + to_text(x) }
  fn noisy(acc: integer, x: integer) -> integer needs Console {
    print("x" + to_text(x))
    acc + x
  }
}

class Main {
  fn main() needs Console {
    print(to_text(fold(range(5), 0, Agg.add)))
    print(fold(range(4), "", Agg.cat))
    print(to_text(fold(range(0), 7, Agg.add)))
    print(to_text(fold(range(2), 0, Agg.noisy)))
  }
}
"#;

#[test]
fn fold_is_a_left_fold_and_the_binary_agrees() {
    let dir = std::env::temp_dir().join(format!("nerva-fold"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), FOLD).unwrap();
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(run, "10\n0123\n7\nx0\nx1\n1\n");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

mod common;
