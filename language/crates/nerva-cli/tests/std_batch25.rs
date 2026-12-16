//! RFC-045: `ResultOps.map_err`, a typed error made from a `text` error before `?`.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.result

type Kind = BadNumber | TooBig

type AppError { kind: Kind, detail: text }

class AppErrors {
  fn from_text(m: text) -> AppError { AppError(BadNumber, m) }
  fn too_big(n: integer) -> AppError { AppError(TooBig, "over " + to_text(n)) }
}

class Raw {
  fn number(t: text) -> Result<integer, text> {
    if t == "x" {
      return Err("not a number: x")
    }
    Ok(length(t) * 10 + 2)
  }
}

class Lab {
  fn parse(t: text) -> Result<integer, AppError> {
    let n = ResultOps.map_err(Raw.number(t), AppErrors.from_text)?
    if n > 100 {
      return Err(AppErrors.too_big(100))
    }
    Ok(n)
  }

  fn show(r: Result<integer, AppError>) -> text {
    match r {
      Ok(n) => "ok:" + to_text(n),
      Err(e) => match e.kind {
        BadNumber => "bad:" + e.detail,
        TooBig => "big:" + e.detail,
      },
    }
  }

  fn main() needs Console {
    print(Lab.show(Lab.parse("ab")) + " " + Lab.show(Lab.parse("x")) + " " + Lab.show(Lab.parse("abcdefghij")))
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn check(src: &str, tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch25-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = std::env::temp_dir().join("nerva-std-batch25");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "ok:22 bad:not a number: x big:over 100\n", "{out}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_callback_that_does_not_take_the_error_is_refused() {
    let src = "import std.result\n\nclass Lab {\n  fn f(r: Result<integer, text>) -> Result<integer, text> {\n    ResultOps.map_err(r, Lab.n)\n  }\n  fn n(x: integer) -> text { \"a\" }\n}\n";
    assert!(check(src, "bad").contains("E0201"));
}

#[test]
fn a_list_is_not_a_result() {
    let src = "import std.result\n\nclass Lab {\n  fn n(x: text) -> text { x }\n  fn f(r: List<text>) -> integer {\n    let q = ResultOps.map_err(r, Lab.n)\n    1\n  }\n}\n";
    assert!(check(src, "list").contains("E0201"));
}

#[test]
fn question_mark_without_conversion_points_at_map_err() {
    let src = "import std.num\n\ntype AppError { detail: text }\n\nclass Lab {\n  fn f(t: text) -> Result<integer, AppError> {\n    let n = NumOps.parse_int(t)?\n    Ok(n)\n  }\n}\n";
    let out = check(src, "hint");
    assert!(out.contains("E0205") && out.contains("map_err"), "{out}");
}

#[test]
fn an_error_can_hold_its_cause() {
    let src = "type Kind = Io | Parse\n\ntype AppError { kind: Kind, detail: text, cause: Option<AppError> }\n\nclass Lab {\n  fn depth(e: AppError) -> integer {\n    match e.cause {\n      Some(c) => 1 + Lab.depth(c),\n      None => 0,\n    }\n  }\n\n  fn main() needs Console {\n    print(to_text(Lab.depth(AppError(Parse, \"load\", Some(AppError(Io, \"disk\", None))))))\n  }\n}\n";
    let dir = std::env::temp_dir().join("nerva-std-batch25-cause");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "1\n");
}
