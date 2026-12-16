//! RFC-043 batch 21: `read_lines(path, offset, count)`, reading a JSON-lines file in chunks with no stream type.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json
import std.text

class Sum {
  fn add(acc: integer, line: text) -> integer {
    match Json.integer_at(line, "$.n") {
      Ok(Some(n)) => acc + n,
      _ => acc,
    }
  }

  fn bytes(acc: integer, line: text) -> integer { acc + TextOps.byte_length(line) }

  fn walk(path: text, offset: integer, total: integer, chunks: integer) -> text needs Filesystem {
    match read_lines(path, offset, 2) {
      Ok(lines) => if count(lines) == 0 { to_text(total) + " in " + to_text(chunks) + " chunks" } else { Sum.walk(path, fold(lines, offset, Sum.bytes), fold(lines, total, Sum.add), chunks + 1) },
      Err(e) => e,
    }
  }

  fn main() needs Console, Filesystem {
    let path = temp_path("nerva-batch21.jsonl")
    let _w = write_file(path, "{\"n\":1}\n{\"n\":20}\n{\"n\":300}\n{\"n\":4000}\n{\"n\":50000}")
    print(Sum.walk(path, 0, 0, 0))
    print(match read_lines(path, 0, 0) { Ok(_) => "ok", Err(e) => e })
    print(match read_lines(path, 9999, 2) { Ok(l) => to_text(count(l)), Err(e) => e })
    print(match read_lines("/no/such/file", 0, 1) { Ok(_) => "ok", Err(_) => "missing" })
  }
}
"#;

const TESTS: &str = r#"import main

test for Sum {
  test "an in-memory file is read in the same chunks" {
    bind Filesystem to MemFs()
    let _w = write_file("/mem/a.jsonl", "a\nb\nc")
    assert read_lines("/mem/a.jsonl", 0, 2) == Ok(["a\n", "b\n"])
    assert read_lines("/mem/a.jsonl", 4, 5) == Ok(["c"])
    assert read_lines("/mem/a.jsonl", 5, 5) == Ok([])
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
    let dir = std::env::temp_dir().join("nerva-std-batch21");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "54321 in 3 chunks\noffset must be 0 or more and count at least 1\n0\nmissing\n", "{out}");
    assert!(run(Command::new(BIN).arg("test").arg(&dir)).ends_with("1 passed, 0 failed\n"));
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}
