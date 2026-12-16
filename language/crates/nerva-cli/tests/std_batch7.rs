//! RFC-043 seventh batch: `TokenOps.uuid`, `Url.query_encode`, `DateTime` weekends, ISO weeks and business days,
//! `NumOps` sign/isqrt/lcm, `TextOps` title_case/replace_first. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.url
import std.text
import std.num
import std.datetime
import std.tokens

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

  fn b(r: Result<bool, text>) -> text {
    match r {
      Ok(true) => "ok:T ",
      Ok(false) => "ok:F ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn urls() -> text {
    Lab.t(Url.query_encode(["a", "b c"], ["1", "x&y"])) + Lab.t(Url.query_encode(["a"], []))
  }

  fn dates() -> text {
    Lab.b(DateTime.is_weekend("2024-03-02")) + Lab.i(DateTime.iso_week("2024-12-30")) + Lab.i(DateTime.iso_week("2021-01-03")) + Lab.i(DateTime.iso_week("2024-01-01")) + Lab.t(DateTime.add_business_days("2024-03-01", 1)) + Lab.t(DateTime.add_business_days("2024-03-02", 1)) + Lab.t(DateTime.add_business_days("2024-03-04", -1)) + Lab.t(DateTime.add_business_days("2024-03-02", 0)) + Lab.t(DateTime.add_business_days("2024-03-01", 5)) + Lab.t(DateTime.add_business_days("2024-03-01", 200000))
  }

  fn nums() -> text {
    to_text(NumOps.sign(-5)) + to_text(NumOps.sign(0)) + " " + Lab.i(NumOps.isqrt(16)) + Lab.i(NumOps.isqrt(17)) + Lab.i(NumOps.isqrt(-1)) + Lab.i(NumOps.isqrt(9223372036854775807)) + Lab.i(NumOps.lcm(4, 6)) + Lab.i(NumOps.lcm(0, 5)) + Lab.i(NumOps.lcm(9223372036854775807, 2))
  }

  fn texts() -> text {
    TextOps.title_case("hELLO  wORLD") + " " + TextOps.replace_first("a-b-c", "-", "+") + " " + TextOps.replace_first("abc", "", "x")
  }

  fn id() -> text needs TokenOps { TokenOps.uuid() }

  fn main() needs Console, TokenOps {
    print(Lab.urls())
    print(Lab.dates())
    print(Lab.nums())
    print(Lab.texts())
    let u = Lab.id()
    print(to_text(length(u)) + " " + to_text(TextOps.count(u, "-")))
  }
}
"#;

const TESTS: &str = r#"import main

test for Lab {
  test "a uuid carries the version and variant bits" {
    bind Crypto to FixedToken("0123456789abcdef0123456789abcdef")
    assert Lab.id() == "01234567-89ab-4def-8123-456789abcdef"
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch7-{tag}"));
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
fn run_and_build_agree() {
    let dir = project("run");
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        "ok:a=1&b%20c=x%26y err:keys and values differ in length ",
        "ok:T ok:1 ok:53 ok:1 ok:2024-03-04 ok:2024-03-04 ok:2024-03-01 ok:2024-03-02 ok:2024-03-08 err:200000 business days is more than 100000 ",
        "-10 ok:4 ok:4 err:the square root of a negative number ok:3037000499 ok:12 ok:0 err:integer overflow ",
        "Hello  World a+b-c abc",
        "36 4",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want);
    let text = out(Command::new(BIN).arg("test").arg(&dir));
    assert!(text.ends_with("1 passed, 0 failed\n"), "{text}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}
