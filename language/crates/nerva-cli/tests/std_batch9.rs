//! RFC-043 ninth batch: the older text, character and sort built-ins are contract operations (`TextOps`, `CharOps`,
//! `NumOps`), and the bare names are gone. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.text
import std.char
import std.num
import std.json

class Lab {
  fn o(v: Option<text>) -> text {
    match v {
      Some(x) => "some:" + x + " ",
      None => "none ",
    }
  }

  fn main() needs Console {
    print(Lab.o(TextOps.strip_prefix("foobar", "foo")) + TextOps.remove_prefix("foobar", "x") + " " + TextOps.remove_prefix("foobar", "foo"))
    print(to_text(TextOps.byte_length("héllo")) + to_text(length("héllo")) + " " + TextOps.upper("aé") + TextOps.trim("  a b \t") + TextOps.substring("héllo", 1, 3))
    print(Json.encode(TextOps.split("a,b,,c", ",")) + TextOps.join(["a", "b"], "-") + " " + Json.encode(TextOps.sort(["b", "a", "B"])) + Json.encode(NumOps.sort([3, 1, 2])))
    print(to_text(CharOps.code("A")) + CharOps.from_code(233) + TextOps.translate("hello", "el", "ip") + TextOps.delete_chars("banana", "an") + TextOps.squeeze_chars("aabbbc", "b"))
  }
}
"#;

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch9-{tag}"));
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
        "some:bar foobar bar",
        "65 AÉa béll",
        r#"["a","b","","c"]a-b ["B","a","b"][1,2,3]"#,
        "65éhippobaabc",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want, "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_bare_text_names_are_gone() {
    for call in ["trim(\"x\")", "split_words(\"a b\")", "join_text([\"a\"], \",\")", "char_code(\"a\")", "sort_text([\"a\"])"] {
        let dir = project("gone", &format!("class Main {{\n  fn f() -> unit {{\n    let x = {call}\n  }}\n}}\n"));
        let o = Command::new(BIN).arg("check").arg(&dir).output().unwrap();
        let all = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!o.status.success() && all.contains("unknown function"), "{call}: {all}");
    }
}
