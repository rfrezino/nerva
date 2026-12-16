//! RFC-043 first batch: list helpers, dates, URLs, text and number helpers, encodings and tokens.
//! Interpreter and built binary agree, and `Crypto` has a test double.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json
import std.datetime
import std.url
import std.encoding
import std.list
import std.text
import std.num
import std.path
import std.tokens

type Card { id: integer, title: text }

class Cards {
  fn id_of(c: Card) -> integer { c.id }
  fn title_of(c: Card) -> text { c.title }

  fn t(r: Result<text, text>) -> text {
    match r {
      Ok(v) => "ok:" + v + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn i(r: Result<integer, text>) -> text {
    match r {
      Ok(v) => "ok:" + to_text(v) + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn ot(o: Option<text>) -> text {
    match o {
      Some(v) => "some:" + v + " ",
      None => "none ",
    }
  }

  fn oi(o: Option<integer>) -> text {
    match o {
      Some(v) => "some:" + to_text(v) + " ",
      None => "none ",
    }
  }

  fn query(r: Result<Option<text>, text>) -> text {
    match r {
      Ok(v) => Cards.ot(v),
      Err(e) => "err:" + e + " ",
    }
  }

  fn lists() -> text {
    let xs = [Card(3, "c"), Card(1, "z"), Card(2, "b")]
    Json.encode(ListOps.sort_by(xs, Cards.id_of)) + Json.encode(ListOps.find_by(xs, Cards.id_of, 2)) + Json.encode(ListOps.remove_by(xs, Cards.id_of, 1)) + Json.encode(ListOps.replace_by(xs, Cards.id_of, Card(1, "N"))) + Json.encode(ListOps.filter_by(xs, Cards.title_of, "b")) + Cards.oi(ListOps.index_of([5, 6, 7], 7))
  }

  fn dates() -> text {
    Cards.t(DateTime.add_days("2024-02-28", 2)) + Cards.t(DateTime.add_days("2024-03-01", -1)) + Cards.i(DateTime.diff_days("2024-01-01", "2025-01-01")) + Cards.i(DateTime.weekday("2024-02-29")) + Cards.t(DateTime.make(2023, 2, 29)) + Cards.t(DateTime.from_unix(86400)) + (if DateTime.valid("2024-13-01") { "valid" } else { "invalid" })
  }

  fn urls() -> text {
    Cards.t(Url.percent_decode("a%20b%C3%A9")) + Cards.t(Url.percent_decode("%zz")) + Url.percent_encode("a b/é") + " " + Cards.query(Url.query_get("?page=2&q=x%20y+z", "q")) + Cards.query(Url.query_get("a=%G", "a"))
  }

  fn texts() -> text {
    Cards.i(NumOps.parse_int("42", 1, 100)) + Cards.i(NumOps.parse_int("500", 1, 100)) + Cards.i(NumOps.parse_int("4x", 1, 100)) + Cards.ot(TextOps.before("a=b=c", "=")) + Cards.ot(TextOps.after("a=b=c", "=")) + TextOps.pad_left("7", 3, "0") + " " + (if TextOps.eq_ignore_case("Ab", "aB") { "eq " } else { "ne " }) + Cards.oi(TextOps.last_index_of("a/b/c", "/")) + PathOps.join("data/", "x.json")
  }

  fn encodings() -> text {
    Encoding.hex_encode("hi") + " " + Encoding.base64_encode("foob") + " " + Cards.t(Encoding.base64_decode("Zm9vYg==")) + Cards.t(Encoding.hex_decode("zz")) + Cards.t(Encoding.base64_decode("Zg="))
  }

  fn hex_of(t: text) -> text { Encoding.hex_encode(t) }

  fn token() -> text needs TokenOps { TokenOps.random(4) }

  fn main() needs Console, TokenOps {
    print(Cards.lists())
    print(Cards.dates())
    print(Cards.urls())
    print(Cards.texts())
    print(Cards.encodings())
    print(to_text(length(Cards.token())))
  }
}
"#;

const FAKE: &str = r#"import std.encoding

infra FakeEncoding satisfies Encoding {
  fn hex_encode(text: text) -> text { "HEX" }
  fn hex_decode(hex: text) -> Result<text, text> { Err("fake") }
  fn base64_encode(text: text) -> text { "B64" }
  fn base64_decode(base64: text) -> Result<text, text> { Err("fake") }
  fn base64url_encode(text: text) -> text { "fake" }
  fn base64url_decode(base64: text) -> Result<text, text> { Err("fake") }
}
"#;

const FAKE_TOKENS: &str = r#"import std.tokens

infra FakeTokens satisfies TokenOps {
  fn random(bytes: integer) -> text { "fixed" }
  fn uuid() -> text { "fixed-uuid" }
}
"#;

const TESTS: &str = r#"import main
import infra.fake_encoding
import infra.fake_tokens

test for Cards {
  test "tokens come from the double" {
    bind Crypto to FixedToken("aa bb")
    assert Cards.token() == "aa"
    assert Cards.token() == "bb"
    assert Cards.token() == "bb"
  }

  test "a test replaces a std contract with its own implementation" {
    assert Cards.hex_of("hi") == "6869"
    bind Encoding to FakeEncoding
    assert Cards.hex_of("hi") == "HEX"
  }

  test "a test replaces an impure std contract too" {
    bind TokenOps to FakeTokens
    assert Cards.token() == "fixed"
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch1-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::create_dir_all(dir.join("infra")).unwrap();
    std::fs::write(dir.join("infra/fake_encoding.nrv"), FAKE).unwrap();
    std::fs::write(dir.join("infra/fake_tokens.nrv"), FAKE_TOKENS).unwrap();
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
fn run_test_and_build_agree() {
    let dir = project("run");
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let head: Vec<&str> = run.lines().take(5).collect();
    assert_eq!(
        head,
        [
            r#"[{"id":1,"title":"z"},{"id":2,"title":"b"},{"id":3,"title":"c"}]{"id":2,"title":"b"}[{"id":3,"title":"c"},{"id":2,"title":"b"}][{"id":3,"title":"c"},{"id":1,"title":"N"},{"id":2,"title":"b"}][{"id":2,"title":"b"}]some:2 "#,
            "ok:2024-03-01 ok:2024-02-29 ok:366 ok:4 err:invalid date 2023-2-29 ok:1970-01-02 invalid",
            "ok:a bé err:bad percent escape at byte 0 of `%zz` a%20b%2F%C3%A9 some:x y z err:bad percent escape at byte 0 of `%G` ",
            "ok:42 err:`500` is out of range 1 to 100 err:`4x` is not an integer some:a some:b=c 007 eq some:3 data/x.json",
            "6869 Zm9vYg== ok:foob err:Invalid character 'z' at position 0 err:base64 length must be a multiple of 4 ",
        ]
    );
    assert_eq!(run.lines().nth(5), Some("8"), "{run}"); // TokenOps.random(4) is 8 hex characters
    let text = out(Command::new(BIN).arg("test").arg(&dir));
    assert!(text.ends_with("3 passed, 0 failed\n"), "{text}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}
