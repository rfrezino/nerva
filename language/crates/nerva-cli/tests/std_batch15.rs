//! RFC-043 batch 15: `OptionOps` and `ResultOps`. Interpreter and built binary agree; the checker types them from the arguments.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.option
import std.result
import std.num
import std.text

class Lab {
  fn b(v: bool) -> text { if v { "true" } else { "false" } }

  fn main() needs Console {
    print(to_text(OptionOps.unwrap_or(TextOps.find("ab", "b"), 9)))
    print(to_text(OptionOps.unwrap_or(TextOps.find("ab", "z"), 9)))
    print(Lab.b(OptionOps.is_some(TextOps.find("ab", "b"))))
    print(Lab.b(OptionOps.is_none(TextOps.find("ab", "b"))))
    print(to_text(ResultOps.unwrap_or(NumOps.parse_int("12", 0, 99), 0)))
    print(to_text(ResultOps.unwrap_or(NumOps.parse_int("x", 0, 99), -1)))
    print(Lab.b(ResultOps.is_ok(NumOps.parse_int("x", 0, 99))))
    print(Lab.b(ResultOps.is_err(NumOps.parse_int("x", 0, 99))))
    print(to_text(OptionOps.unwrap_or(ResultOps.ok(NumOps.parse_int("7", 0, 99)), 0)))
    print(OptionOps.unwrap_or(ResultOps.error(NumOps.parse_int("7", 0, 99)), "none"))
  }
}
"#;

fn project(tag: &str, main: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch15-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), main).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = project("run", MAIN);
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(run, "1\n9\ntrue\nfalse\n12\n-1\nfalse\ntrue\n7\nnone\n", "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

fn check_json(tag: &str, body: &str) -> String {
    let dir = project(tag, &format!("import std.option\nimport std.result\nclass Main {{\n  {body}\n}}\n"));
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_wrong_argument_is_refused() {
    let bad_default = check_json("default", "fn f(o: Option<integer>) -> integer { OptionOps.unwrap_or(o, \"x\") }");
    assert!(bad_default.contains("E0201"), "{bad_default}");
    let not_option = check_json("notopt", "fn f() -> bool { OptionOps.is_some(5) }");
    assert!(not_option.contains("E0201"), "{not_option}");
    let not_result = check_json("notres", "fn f(o: Option<integer>) -> bool { ResultOps.is_ok(o) }");
    assert!(not_result.contains("E0201"), "{not_result}");
    let ok = check_json("ok", "fn f(r: Result<integer, text>) -> integer { OptionOps.unwrap_or(ResultOps.ok(r), 0) }");
    assert!(!ok.contains("\"E02"), "{ok}");
}
