//! RFC-043 batch 16: `LogOps` over the `Logging` capability. A test binds `MemLog` and reads `LogOps.lines()`;
//! a real run writes `LEVEL message` to stderr; interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.log

class Lab {
  fn work(n: integer) -> integer needs LogOps {
    LogOps.info("start " + to_text(n))
    LogOps.warn("careful")
    n + 1
  }

  fn main() needs Console, LogOps {
    print(to_text(Lab.work(1)))
    LogOps.error("done")
  }
}
"#;

const TESTS: &str = r#"import main
import std.log

test for Lab {
  test "lines are captured in order" {
    bind Logging to MemLog()
    assert Lab.work(4) == 5
    assert LogOps.lines() == ["INFO start 4", "WARN careful"]
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch16-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    dir
}

fn run(cmd: &mut Command) -> (String, String) {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

#[test]
fn run_test_and_build_agree() {
    let dir = project("run");
    let (out, err) = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "2\n");
    assert_eq!(err, "INFO start 1\nWARN careful\nERROR done\n");
    let (text, _) = run(Command::new(BIN).arg("test").arg(&dir));
    assert!(text.ends_with("1 passed, 0 failed\n"), "{text}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), (out, err));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_caller_must_declare_the_contract() {
    let dir = std::env::temp_dir().join("nerva-std-batch16-needs");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "import std.log\n\nclass Lab {\n  fn f() -> unit {\n    LogOps.info(\"x\")\n  }\n}\n").unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(String::from_utf8_lossy(&o.stdout).contains("E0301"));
}
