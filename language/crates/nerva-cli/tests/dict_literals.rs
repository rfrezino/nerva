//! RFC-051: `{k: v}` dictionary literals. Interpreter and built binary agree; the refused forms keep their codes.
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json
import std.map

type Limit { name: text, max: integer }

class Main {
  fn counts() -> Map<text, integer> { {"a": 1, "b": 2} }

  fn limit(l: Limit) -> text {
    Json.encode({"name": l.name, "max": l.max, "tags": ["x", "y"], "ok": true, "nested": {"k": 1}, "none": None})
  }

  fn empty() -> Map<text, integer> { {} }

  fn pick(n: integer) -> Map<text, integer> {
    match n {
      1 => {"one": 1},
      _ => MapOps.new()
    }
  }

  fn main() needs Console {
    print(Json.encode(Main.counts()))
    print(Main.limit(Limit("publish", 20)))
    print(to_text(MapOps.count(Main.empty())))
    print(Json.encode(Main.pick(1)))
    print(Json.encode({1: "a", 2: "b"}))
    print(if MapOps.get({"a": 1}, "a") == Some(1) { "true" } else { "false" })
  }
}
"#;

const TESTS: &str = r#"import main
import std.json

test for Main {
  test "A dictionary is a Map and encodes as a JSON object" {
    assert Main.counts() == {"a": 1, "b": 2}
    assert Main.counts() == {"b": 2, "a": 1}
    assert Json.encode(Main.counts()) == "{\"a\":1,\"b\":2}"
    assert Main.limit(Limit("p", 3)) == "{\"max\":3,\"name\":\"p\",\"nested\":{\"k\":1},\"none\":null,\"ok\":true,\"tags\":[\"x\",\"y\"]}"
  }
}
"#;

fn project(tag: &str, main: &str, tests: Option<&str>) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-dict-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), main).unwrap();
    if let Some(t) = tests {
        std::fs::write(dir.join("tests/main.nrvt"), t).unwrap();
    }
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_test_and_build_agree() {
    let dir = project("ok", MAIN, Some(TESTS));
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(run, "{\"a\":1,\"b\":2}\n{\"max\":20,\"name\":\"publish\",\"nested\":{\"k\":1},\"none\":null,\"ok\":true,\"tags\":[\"x\",\"y\"]}\n0\n{\"one\":1}\n{\"1\":\"a\",\"2\":\"b\"}\ntrue\n");
    let tested = out(Command::new(BIN).arg("test").arg(&dir));
    assert!(tested.contains("1 passed, 0 failed"), "{tested}");
    let bin = dir.join("prog.bin");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(&bin)), run);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refused_forms_keep_their_codes() {
    let src = "class Main {\n  fn bad() -> integer {\n    let _a = {\"x\": 1, \"y\": \"z\"}\n    let _b = {1: 1, 2: \"z\"}\n    let _c = {\"k\": 1, 2: 3}\n    let _d = {1.5: 1}\n    0\n  }\n}\n";
    let dir = project("bad", src, None);
    let o = Command::new(BIN).arg("check").arg(&dir).arg("--read-only").output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    // mixed values under integer keys, a key of another type, and a decimal key
    assert!(text.contains("main.nrv:4:14: error[E0201]: the values of a dictionary have different types"), "{text}");
    assert!(text.contains("main.nrv:5:23: error[E0201]: expected text, found integer"), "{text}");
    assert!(text.contains("main.nrv:6:15: error[E0201]: a dictionary key is integer, text, bool, an enum or an alias of one, found decimal"), "{text}");
    // mixed values under text keys are a JSON document, so line 3 is accepted
    assert!(!text.contains("main.nrv:3:"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
