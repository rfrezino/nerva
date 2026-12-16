//! RFC-043 eleventh batch: `DateTime` UTC offsets, RFC 3339 and local date/time. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.datetime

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

  fn main() needs Console {
    print(Lab.i(DateTime.parse_offset("+02:00")) + Lab.i(DateTime.parse_offset("-05:30")) + Lab.i(DateTime.parse_offset("Z")) + Lab.i(DateTime.parse_offset("+24:00")))
    print(Lab.t(DateTime.format_offset(19800)) + Lab.t(DateTime.format_offset(-3600)) + Lab.t(DateTime.format_offset(0)) + Lab.t(DateTime.format_offset(30)))
    print(Lab.t(DateTime.format_rfc3339(1709251199, 7200)) + Lab.t(DateTime.format_rfc3339(1709251199, 0)))
    print(Lab.i(DateTime.parse_rfc3339("2024-03-01T01:59:59+02:00")) + Lab.i(DateTime.parse_rfc3339("2024-02-29T18:29:59-05:30")) + Lab.i(DateTime.parse_rfc3339("2024-02-29T23:59:59.5Z")))
    print(Lab.t(DateTime.local_date(1709251199, 7200)) + Lab.t(DateTime.local_date(1709251199, 0)) + Lab.t(DateTime.local_time(1709251199, -19800)))
  }
}
"#;

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch11-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    dir
}

#[test]
fn run_and_build_agree() {
    let dir = project("run", MAIN);
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        "ok:7200 ok:-19800 ok:0 err:invalid offset `+24:00`: expected Z or +HH:MM ",
        "ok:+05:30 ok:-01:00 ok:+00:00 err:offset 30 seconds is not a whole minute within 24 hours ",
        "ok:2024-03-01T01:59:59+02:00 ok:2024-02-29T23:59:59+00:00 ",
        "ok:1709251199 ok:1709251199 err:invalid timestamp `2024-02-29T23:59:59.5Z`: expected YYYY-MM-DDTHH:MM:SS followed by Z or +HH:MM ",
        "ok:2024-03-01 ok:2024-02-29 ok:18:29:59 ",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want, "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

