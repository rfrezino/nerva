//! RFC-043 batch 18: `ProcessOps` over the `Process` capability, no shell. A test binds `FixedProcess`.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.process

class Lab {
  fn t(r: Result<text, text>) -> text {
    match r {
      Ok(v) => "ok:" + v + "|",
      Err(e) => "err:" + e + "|",
    }
  }

  fn run() -> text needs ProcessOps {
    Lab.t(ProcessOps.run("echo", ["a b", "$HOME"])) + Lab.t(ProcessOps.run("sh", ["-c", "echo oops >&2; exit 3"])) + Lab.t(ProcessOps.run("sh", ["-c", "exit 4"])) + Lab.t(ProcessOps.run("no-such-program-xyz", [])) + Lab.t(ProcessOps.run_within("sleep", ["5"], 1)) + Lab.t(ProcessOps.run_within("echo", ["fast"], 5)) + Lab.t(ProcessOps.run_within("echo", [], 0))
  }

  fn main() needs Console, ProcessOps {
    print(Lab.run())
  }
}
"#;

const TESTS: &str = r#"import main
import std.process

test for Lab {
  test "a fixed process answers by program name" {
    bind Process to FixedProcess("git=main\ngit status=clean\nnode=v20")
    assert ProcessOps.run("git", ["branch"]) == Ok("main")
    assert ProcessOps.run("git", ["status"]) == Ok("clean")
    assert ProcessOps.run("make", []) == Err("make: no such program")
    assert ProcessOps.run_within("node", [], 3) == Ok("v20")
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_test_and_build_agree() {
    let dir = std::env::temp_dir().join("nerva-std-batch18");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert!(out.starts_with("ok:a b $HOME\n|err:oops|err:sh: exit status: 4|err:no-such-program-xyz: "), "{out}");
    assert!(out.ends_with("err:sleep: timed out after 1 seconds|ok:fast\n|err:seconds must be at least 1|\n"), "{out}");
    assert!(run(Command::new(BIN).arg("test").arg(&dir)).ends_with("1 passed, 0 failed\n"));
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    // a fixed process ignores the limit and answers by name

    let _ = std::fs::remove_dir_all(&dir);
}
