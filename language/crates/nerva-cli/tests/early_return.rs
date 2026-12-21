//! `return` and `if` without `else` (RFC-044): a guard returns early, an `if` with no `return` runs for its effect.
//! The program behaves the same under `nerva run` and a built binary; misplaced `return` is refused with E0714.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.log
import std.option
import std.num

class Lab {
  fn find_big(xs: List<integer>) -> integer {
    for x in xs {
      if x > 5 {
        return x
      }
    }
    -1
  }

  fn pick(t: text) -> text {
    match NumOps.parse_int(t, 0, 9) {
      Ok(n) => {
        if n > 4 {
          return "high"
        }
        "low"
      }
      Err(e) => {
        return "bad"
      }
    }
  }

  fn both(n: integer) -> integer {
    if n > 0 {
      return 1
    } else {
      2
    }
  }

  fn digit(t: text) -> text needs LogOps {
    match NumOps.parse_int(t, 0, 9) {
      Ok(n) => {
        LogOps.info("digit " + t)
        to_text(n + 1)
      }
      Err(e) => {
        LogOps.warn(e)
        "?"
      }
    }
  }

  fn grade(n: integer) -> text {
    if n < 0 {
      return "negative"
    }
    if n == 0 {
      return "zero"
    }
    if n > 100 {
      if n > 1000 {
        return "huge"
      }
      return "big"
    }
    "small"
  }

  fn first_big(xs: List<integer>, i: integer) -> integer {
    if i >= count(xs) {
      return -1
    }
    let x = OptionOps.unwrap_or(get(xs, i), 0)
    if x > 5 {
      return x
    }
    Lab.first_big(xs, i + 1)
  }

  fn noisy(n: integer) -> unit needs LogOps {
    if n > 1 {
      LogOps.info("big " + to_text(n))
    }
    if n < 0 {
      return
    }
    LogOps.info("done " + to_text(n))
  }

  fn deep(n: integer, acc: integer) -> integer {
    if n == 0 {
      return acc
    }
    Lab.deep(n - 1, acc + 1)
  }

  fn main() needs Console, LogOps {
    print(Lab.grade(-5) + " " + Lab.grade(0) + " " + Lab.grade(7) + " " + Lab.grade(500) + " " + Lab.grade(5000))
    print(to_text(Lab.first_big([1, 3, 6, 8], 0)) + " " + to_text(Lab.first_big([1, 3], 0)))
    Lab.noisy(5)
    Lab.noisy(-1)
    print(to_text(Lab.deep(50000, 0)))
    print(Lab.digit("4") + Lab.digit("x"))
    print(to_text(Lab.find_big([1, 7, 9])) + " " + to_text(Lab.find_big([1])) + " " + Lab.pick("8") + " " + Lab.pick("2") + " " + Lab.pick("z") + " " + to_text(Lab.both(3)) + to_text(Lab.both(-3)))
  }
}
"#;

const TESTS: &str = r#"import main
import std.log

test for Lab {
  test "a guard returns early" {
    assert Lab.grade(-1) == "negative"
    assert Lab.first_big([9], 0) == 9
  }

  test "an if with no else runs for its effect" {
    bind Logging to MemLog()
    Lab.noisy(3)
    Lab.noisy(-2)
    assert LogOps.lines() == ["INFO big 3", "INFO done 3"]
  }
}
"#;

fn run(cmd: &mut Command) -> (String, String) {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

#[test]
fn run_test_and_build_agree() {
    let dir = std::env::temp_dir().join("nerva-early-return");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let (out, err) = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "negative zero small big huge\n6 -1\n50000\n5?\n7 -1 high low bad 12\n");
    assert_eq!(err, "INFO big 5\nINFO done 5\nINFO digit 4\nWARN `x` is not an integer\n");
    let (t, _) = run(Command::new(BIN).arg("test").arg(&dir));
    assert!(t.ends_with("2 passed, 0 failed\n"), "{t}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), (out, err));
    let _ = std::fs::remove_dir_all(&dir);
}

fn check(tag: &str, body: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-early-return-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), format!("class Lab {{\n\n{body}\n\n}}\n")).unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_misplaced_or_mistyped_return_is_refused() {
    let in_test = {
        let dir = std::env::temp_dir().join("nerva-early-return-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::write(dir.join("main.nrv"), "class Lab {\n\n  fn f() -> integer { 1 }\n\n}\n").unwrap();
        std::fs::write(dir.join("tests/main.nrvt"), "import main\n\ntest for Lab {\n  test \"t\" {\n    return\n  }\n}\n").unwrap();
        let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    assert!(in_test.contains("E0714"), "{in_test}");
    let wrong_type = check("type", "  fn f(n: integer) -> integer {\n    if n > 0 {\n      return \"x\"\n    }\n    2\n  }");
    assert!(wrong_type.contains("E02"), "{wrong_type}");
    let in_loop_wrong = check("loop", "  fn f(xs: List<integer>) -> integer {\n    for x in xs {\n      return \"x\"\n    }\n    0\n  }");
    assert!(in_loop_wrong.contains("E02"), "{in_loop_wrong}");
    let no_value = check("none", "  fn f(n: integer) -> integer {\n    for x in [n] {\n      return\n    }\n    0\n  }");
    assert!(no_value.contains("E02"), "{no_value}");
    let dead = check("dead", "  fn f(n: integer) -> integer {\n    return 1\n    n\n  }");
    assert!(dead.contains("W0716"), "{dead}");
    let no_value = check("novalue", "  fn f(xs: List<integer>) -> integer {\n    for x in xs {\n      return x\n    }\n  }");
    assert!(no_value.contains("not a value") && no_value.contains("E0201"), "{no_value}");
    let ok = check("ok", "  fn f(n: integer) -> integer {\n    if n > 0 {\n      return 1\n    }\n    2\n  }");
    assert!(!ok.contains("\"E0"), "{ok}");
}
