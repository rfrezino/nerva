//! RFC-043 fourteenth batch: `JsonLines`. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.jsonlines
import std.json
import std.text

type Card { id: integer, title: text }

class Lab {
  fn lines(r: Result<List<text>, text>) -> text {
    match r {
      Ok(v) => TextOps.join(v, "|") + " " + to_text(count(v)),
      Err(e) => "err:" + e,
    }
  }

  fn text(r: Result<text, text>) -> text {
    match r {
      Ok(v) => TextOps.join(TextOps.lines(v), "|"),
      Err(e) => "err:" + e,
    }
  }

  fn prefixed(r: Result<List<text>, text>) -> text {
    match r {
      Ok(v) => "ok",
      Err(e) => if TextOps.starts_with(e, "line 2:") { "T" } else { "F:" + e },
    }
  }

  fn typed() -> text {
    match JsonLines.to_array("{\"id\":1,\"title\":\"a\"}\n{\"id\":2,\"title\":\"b\"}\n") {
      Err(e) => "err:" + e,
      Ok(arr) => match Json.decode_list(arr, Card) {
        Err(e) => "err:" + e,
        Ok(cs) => to_text(count(cs)) + " " + Lab.text(JsonLines.from_array(Json.encode(cs))),
      },
    }
  }

  fn main() needs Console {
    let raw = "{\"b\":1,\"a\":2}\n\n[1, 2]\n"
    print(Lab.lines(JsonLines.parse(raw)))
    print(Lab.prefixed(JsonLines.parse("{\"a\":1}\n{oops}\n")))
    print(Lab.text(JsonLines.write(["{\"b\":1}", "[ 1 ]"])))
    print(Lab.text(JsonLines.to_array(raw)))
    print(Lab.typed())
    print(Lab.text(JsonLines.from_array("{}")))
  }
}
"#;

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch14-{tag}"));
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
        r#"{"a":2,"b":1}|[1,2] 2"#,
        "T",
        r#"{"b":1}|[1]"#,
        r#"[{"a":2,"b":1},[1,2]]"#,
        r#"2 {"id":1,"title":"a"}|{"id":2,"title":"b"}"#,
        "err:expected a JSON array, found object",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want, "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

