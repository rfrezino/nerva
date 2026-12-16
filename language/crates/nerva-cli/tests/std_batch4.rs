//! RFC-043 fourth batch: timestamp arithmetic, `NumOps.checked_div`/`checked_rem`,
//! `TextOps.pad_right`/`truncate`, `DurationOps`. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.text
import std.num
import std.datetime
import std.duration

class Lab {
  fn i(r: Result<integer, text>) -> text {
    match r {
      Ok(v) => "ok:" + to_text(v) + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn t(r: Result<text, text>) -> text {
    match r {
      Ok(v) => "ok:" + v + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn times() -> text {
    Lab.t(DateTime.add_seconds("2024-02-29T23:59:59Z", 1)) + Lab.t(DateTime.add_seconds("2024-02-29T23:59:59Z", -86400)) + Lab.i(DateTime.seconds_between("2024-03-01T00:00:00Z", "2024-02-29T23:59:59Z")) + Lab.t(DateTime.add_seconds("bad", 1))
  }

  fn nums() -> text {
    Lab.i(NumOps.checked_div(7, 2)) + Lab.i(NumOps.checked_div(-7, 2)) + Lab.i(NumOps.checked_rem(-7, 2)) + Lab.i(NumOps.checked_div(1, 0)) + Lab.i(NumOps.checked_rem(1, 0))
  }

  fn texts() -> text {
    "[" + TextOps.pad_right("ab", 5, "*") + "][" + TextOps.truncate("héllo", 2) + "][" + TextOps.truncate("ab", 0) + "][" + TextOps.truncate("ab", 9) + "]"
  }

  fn durations() -> text {
    DurationOps.format(93784500000000) + " " + DurationOps.format(0) + " " + DurationOps.format(-90000000000) + " " + Lab.i(DurationOps.parse("1h30m")) + Lab.i(DurationOps.parse("30m1h"))
  }

  fn main() needs Console {
    print(Lab.times())
    print(Lab.nums())
    print(Lab.texts())
    print(Lab.durations())
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch4-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = project("run");
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        "ok:2024-03-01T00:00:00Z ok:2024-02-28T23:59:59Z ok:-1 err:invalid timestamp `bad`: expected YYYY-MM-DDTHH:MM:SSZ (UTC) ",
        "ok:3 ok:-3 ok:-1 err:division by zero err:division by zero ",
        "[ab***][hé][][ab]",
        "1d2h3m4s500ms 0ns -1m30s ok:5400000000000 err:`30m1h` is not a duration: expected units d, h, m, s, ms, us, ns in that order, like 1h30m ",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want);
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}
