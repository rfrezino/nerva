//! RFC-043 twelfth batch: `ErrorOps` error chains. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.error
import std.json

class Lab {
  fn o(v: Option<text>) -> text {
    match v {
      Some(x) => "some:" + x,
      None => "none",
    }
  }

  fn load() -> Result<integer, text> {
    match Lab.open() {
      Ok(n) => Ok(n),
      Err(e) => Err(ErrorOps.wrap("load config", e)),
    }
  }

  fn open() -> Result<integer, text> { Err(ErrorOps.wrap("open file", "not found")) }

  fn main() needs Console {
    let e = match Lab.load() {
      Ok(n) => "none",
      Err(m) => m,
    }
    print(e)
    print(ErrorOps.wrap("", "x") + "|" + ErrorOps.wrap("x", "") + "|" + ErrorOps.wrap("a", "b"))
    print(Json.encode(ErrorOps.chain(e)) + Json.encode(ErrorOps.chain("")))
    print(ErrorOps.outer(e) + "|" + ErrorOps.root(e) + "|" + ErrorOps.outer("") + "|" + ErrorOps.root("one"))
    print(Lab.o(ErrorOps.unwrap(e)) + " " + Lab.o(ErrorOps.unwrap("plain")))
  }
}
"#;

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch12-{tag}"));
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
        "load config: open file: not found",
        "x|x|a: b",
        r#"["load config","open file","not found"][]"#,
        "load config|not found||one",
        "some:open file: not found none",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want, "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

