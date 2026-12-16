//! `Json.kind` reports the JSON type of a top-level field, which `Json.get` erases.
use std::process::Command;

const MAIN: &str = "import std.json\n\nclass Main {\n  fn kind(doc: text, key: text) -> text {\n    match Json.kind(doc, key) { Some(k) => k, None => \"absent\" }\n  }\n}\n";
const TESTS: &str = r#"import main

test for Main {
  test "Reports the type Json.get erases" {
    assert Main.kind("{\"a\":5}", "a") == "number"
    assert Main.kind("{\"a\":\"5\"}", "a") == "string"
    assert Main.kind("{\"a\":true}", "a") == "boolean"
    assert Main.kind("{\"a\":\"true\"}", "a") == "string"
    assert Main.kind("{\"a\":null}", "a") == "null"
    assert Main.kind("{\"a\":{}}", "a") == "object"
    assert Main.kind("{\"a\":[1]}", "a") == "array"
    assert Main.kind("{\"a\":1}", "b") == "absent"
    assert Main.kind("[1]", "a") == "absent"
    assert Main.kind("nope", "a") == "absent"
  }
}
"#;

#[test]
fn json_kind_reports_each_type() {
    let dir = std::env::temp_dir().join(format!("nerva-json-kind"));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("test").arg(&dir).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.ends_with("1 passed, 0 failed\n"), "{text} {}", String::from_utf8_lossy(&out.stderr));
}

mod common;
