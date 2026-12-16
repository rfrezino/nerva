//! RFC-043 third batch: `ListOps.group_by`/`count_by`, `NumOps` arithmetic and decimals, `DateTime` timestamps,
//! `CharOps`, `HashOps`. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json
import std.list
import std.num
import std.datetime
import std.char
import std.hash

type Card { id: integer, title: text }

class Lab {
  fn id_of(c: Card) -> integer { c.id }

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

  fn d(r: Result<decimal, text>) -> text {
    match r {
      Ok(v) => "ok:" + decimal_to_text(v) + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn oi(o: Option<integer>) -> text {
    match o {
      Some(v) => "some:" + to_text(v) + " ",
      None => "none ",
    }
  }

  fn b(v: bool) -> text { if v { "T" } else { "F" } }

  fn lists() -> text {
    let xs = [Card(3, "c"), Card(1, "z"), Card(2, "b"), Card(1, "y")]
    Json.encode(ListOps.group_by(xs, Lab.id_of)) + " " + Json.encode(ListOps.count_by(xs, Lab.id_of))
  }

  fn nums() -> text {
    Lab.i(NumOps.pow(2, 62)) + Lab.i(NumOps.pow(2, 63)) + Lab.i(NumOps.pow(2, -1)) + Lab.i(NumOps.checked_add(9223372036854775807, 1)) + Lab.i(NumOps.checked_mul(3, 4)) + to_text(NumOps.saturating_add(9223372036854775807, 5)) + " " + to_text(NumOps.clamp(15, 1, 10)) + " " + Lab.d(NumOps.parse_decimal("1.50")) + Lab.d(NumOps.parse_decimal("1e5"))
  }

  fn times() -> text {
    Lab.t(DateTime.format_timestamp(1709251199)) + Lab.i(DateTime.parse_timestamp("1970-01-02T00:00:01Z")) + Lab.i(DateTime.parse_timestamp("1970-01-02T00:00:01+00:00"))
  }

  fn chars() -> text {
    Lab.b(CharOps.is_digit("7")) + Lab.b(CharOps.is_digit("77")) + Lab.b(CharOps.is_alpha("é")) + Lab.b(CharOps.is_upper("É")) + Lab.b(CharOps.is_space(" ")) + Lab.b(CharOps.is_punctuation("!")) + Lab.oi(CharOps.digit_value("7")) + Lab.oi(CharOps.digit_value("a"))
  }

  fn hashes() -> text {
    HashOps.sha256("abc") + " " + HashOps.hmac_sha256("Jefe", "what do ya want for nothing?") + " " + Lab.b(HashOps.secure_equals("a", "a")) + Lab.b(HashOps.secure_equals("a", "b")) + Lab.b(HashOps.secure_equals("a", "ab"))
  }

  fn main() needs Console {
    print(Lab.lists())
    print(Lab.nums())
    print(Lab.times())
    print(Lab.chars())
    print(Lab.hashes())
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch3-{tag}"));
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
        r#"{"1":[{"id":1,"title":"z"},{"id":1,"title":"y"}],"2":[{"id":2,"title":"b"}],"3":[{"id":3,"title":"c"}]} {"1":2,"2":1,"3":1}"#,
        "ok:4611686018427387904 err:integer overflow err:the exponent must be 0 or more err:integer overflow ok:12 9223372036854775807 10 ok:1.5 err:`1e5` is not a decimal ",
        "ok:2024-02-29T23:59:59Z ok:86401 err:invalid timestamp `1970-01-02T00:00:01+00:00`: expected YYYY-MM-DDTHH:MM:SSZ (UTC) ",
        "TFTTTTsome:7 none ",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad 5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843 TFF",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want);
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}
