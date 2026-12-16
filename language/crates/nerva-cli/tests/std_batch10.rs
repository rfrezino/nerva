//! RFC-043 tenth batch: `RegexOps` (RE2 syntax over the Rust `regex` crate). Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.regex
import std.json

class Lab {
  fn b(r: Result<bool, text>) -> text {
    match r {
      Ok(true) => "T",
      Ok(false) => "F",
      Err(_) => "err",
    }
  }

  fn o(r: Result<Option<text>, text>) -> text {
    match r {
      Ok(Some(v)) => "some:" + v + " ",
      Ok(None) => "none ",
      Err(_) => "err ",
    }
  }

  fn l(r: Result<List<text>, text>) -> text {
    match r {
      Ok(v) => Json.encode(v) + " ",
      Err(_) => "err ",
    }
  }

  fn ol(r: Result<Option<List<text>>, text>) -> text {
    match r {
      Ok(Some(v)) => Json.encode(v) + " ",
      Ok(None) => "none ",
      Err(_) => "err ",
    }
  }

  fn t(r: Result<text, text>) -> text {
    match r {
      Ok(v) => v + " ",
      Err(_) => "err ",
    }
  }

  fn main() needs Console {
    print(Lab.b(RegexOps.matches("^[a-z]+[0-9]$", "abc1")) + Lab.b(RegexOps.matches("^[a-z]+$", "abc1")) + Lab.b(RegexOps.matches("(", "x")) + " " + Lab.b(Ok(RegexOps.valid("a+"))) + Lab.b(Ok(RegexOps.valid("("))) + Lab.b(Ok(RegexOps.valid("(?=x)"))))
    print(Lab.o(RegexOps.find("[0-9]+", "ab12cd345")) + Lab.o(RegexOps.find("[0-9]+", "abc")) + Lab.l(RegexOps.find_all("[0-9]+", "ab12cd345")) + Lab.l(RegexOps.find_all("[0-9]+", "abc")))
    print(Lab.ol(RegexOps.captures("([a-z]+)@([a-z]+)", "x joe@site y")) + Lab.ol(RegexOps.captures("([a-z]+)@([a-z]+)", "none")) + Lab.ol(RegexOps.captures("(a)(b)?", "a")))
    print(Lab.t(RegexOps.replace("([a-z]+)-([0-9]+)", "ab-12 cd-3", "$2:$1")) + Lab.l(RegexOps.split("[,;]", "a,b;c")) + RegexOps.escape("a.b*c"))
  }
}
"#;

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch10-{tag}"));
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
        "TFerr TFF",
        "some:12 none [\"12\",\"345\"] [] ",
        "[\"joe@site\",\"joe\",\"site\"] none [\"a\",\"a\",\"\"] ",
        "12:ab 3:cd [\"a\",\"b\",\"c\"] a\\.b\\*c",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want, "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

