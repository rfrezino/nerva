//! `bytes` and `BytesOps` (RFC-058): binary data that is not text. `nerva run`, `nerva test` and a built binary agree,
//! the in-memory filesystem keeps octets (and refuses to read invalid UTF-8 as text), and misuse is refused.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.bytes

class Main {
  fn main() needs Console, Filesystem {
    let a = BytesOps.from_text("héllo")
    print(to_text(BytesOps.length(a)))
    print(BytesOps.hex(a))
    print(BytesOps.base64(BytesOps.slice(a, 1, 2)))
    print(to_text(BytesOps.get(a, 0) ?? -1) + " " + to_text(BytesOps.get(a, 99) ?? -1))
    match BytesOps.from_list([0, 255, 16]) {
      Ok(b) => print(BytesOps.hex(b)),
      Err(e) => print(e),
    }
    match BytesOps.from_list([1, 300]) {
      Ok(b) => print(BytesOps.hex(b)),
      Err(e) => print(e),
    }
    match BytesOps.to_text(BytesOps.slice(a, 0, 2)) {
      Ok(t) => print(t),
      Err(e) => print(e),
    }
    let path = temp_path("nerva_bytes_integration.bin")
    match write_bytes(path, BytesOps.concat(a, BytesOps.from_text("!"))) {
      Ok(_) => print("written"),
      Err(e) => print(e),
    }
    match read_bytes(path) {
      Ok(b) => print(BytesOps.hex(b)),
      Err(e) => print(e),
    }
    match read_file(path) {
      Ok(t) => print(t),
      Err(e) => print(e),
    }
    match remove_file(path) {
      Ok(_) => print("removed"),
      Err(e) => print(e),
    }
  }
}
"#;

// The expected output is worked out by hand: "héllo" is 68 c3 a9 6c 6c 6f (é is two octets), `c3 a9` is "w6k=" in base64,
// and `68 c3` stops being UTF-8 at octet 1.
const OUT: &str = "6\n68c3a96c6c6f\nw6k=\n104 -1\n00ff10\nitem 1 is 300: a byte is 0 to 255\nnot valid UTF-8 at byte 1\nwritten\n68c3a96c6c6f21\nhéllo!\nremoved\n";

const TESTS: &str = r#"import main
import std.bytes
import std.result

test for Main {
  setup {
    bind Filesystem to MemFs
  }

  test "the in-memory filesystem keeps octets" {
    let data = ResultOps.unwrap_or(BytesOps.from_list([255, 254, 0]), BytesOps.from_text(""))
    assert write_bytes("/mem/blob", data) == Ok(())
    assert read_bytes("/mem/blob") == Ok(data)
  }

  test "octets that are not UTF-8 cannot be read as text" {
    let data = ResultOps.unwrap_or(BytesOps.from_list([255, 254]), BytesOps.from_text(""))
    assert write_bytes("/mem/t", data) == Ok(())
    assert read_file("/mem/t") == Err("stream did not contain valid UTF-8")
    assert write_bytes("/mem/u", BytesOps.from_text("ok")) == Ok(())
    assert append_bytes("/mem/u", BytesOps.from_text("!")) == Ok(())
    assert read_file("/mem/u") == Ok("ok!")
  }

  test "text written with write_file reads back as bytes" {
    assert write_file("/mem/w", "hi") == Ok(())
    assert read_bytes("/mem/w") == Ok(BytesOps.from_text("hi"))
  }

  test "a missing file is an error, not an empty value" {
    assert read_bytes("/mem/missing") == Err("No such file or directory")
  }

  test "slice clamps and concat joins" {
    let a = BytesOps.from_text("abcd")
    assert BytesOps.to_text(BytesOps.slice(a, 1, 2)) == Ok("bc")
    assert BytesOps.length(BytesOps.slice(a, 9, 1)) == 0
    assert BytesOps.to_text(BytesOps.concat(a, a)) == Ok("abcdabcd")
  }

  test "hex and base64 round trip" {
    let a = BytesOps.from_text("Nerva")
    assert BytesOps.from_hex(BytesOps.hex(a)) == Ok(a)
    assert BytesOps.from_base64("TmVydmE=") == Ok(a)
    assert BytesOps.from_hex("zz") == Err("Invalid character 'z' at position 0")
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
    let dir = std::env::temp_dir().join(format!("nerva-bytes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let (out, _) = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, OUT);
    let (t, _) = run(Command::new(BIN).arg("test").arg(&dir));
    assert!(t.ends_with("6 passed, 0 failed\n"), "{t}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))).0, out);
    let _ = std::fs::remove_dir_all(&dir);
}

fn check(tag: &str, body: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-bytes-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), format!("import std.bytes\nimport std.json\n\nclass Lab {{\n\n{body}\n\n}}\n")).unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn misuse_of_bytes_is_refused() {
    let as_text = check("text", "  fn f() -> text { BytesOps.from_text(\"a\") }");
    assert!(as_text.contains("E0201") && as_text.contains("expected text, found bytes"), "{as_text}");
    let as_bytes = check("bytes", "  fn f() -> bytes { \"a\" }");
    assert!(as_bytes.contains("E0201"), "{as_bytes}");
    let json = check("json", "  fn f() -> text { Json.encode(BytesOps.from_text(\"a\")) }");
    assert!(json.contains("E0201") && json.contains("has no JSON form"), "{json}");
    let not_a_byte = check("eq", "  fn f(b: bytes) -> bool { b == 1 }");
    assert!(not_a_byte.contains("E02"), "{not_a_byte}");
    let ok = check("ok", "  fn f(b: bytes) -> integer { BytesOps.length(b) }");
    assert!(!ok.contains("\"E0"), "{ok}");
}
