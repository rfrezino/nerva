//! Enum variants that carry one value (RFC-036 D3): the checker's refusals, and run / build parity.
use std::process::Command;

const TYPE: &str = "type Fail = Truncated(integer) | Named(text) | Empty\n\n";

fn check(tag: &str, body: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-enum-payload-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), format!("{TYPE}class Main {{\n  {body}\n}}\n")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", dir.to_str().unwrap(), "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn a_variant_carries_at_most_one_value() {
    let dir = std::env::temp_dir().join(format!("nerva-enum-payload-two-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "type Bad = One(integer, text) | Two\n\nclass Main {\n  fn f() -> integer { 1 }\n}\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", dir.to_str().unwrap(), "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(String::from_utf8_lossy(&out.stdout).contains("E0206"));
}

#[test]
fn construction_and_match_type_check() {
    let ok = "fn f(e: Fail) -> integer { match e { Truncated(n) => n, Named(s) => length(s), Empty => 0 } }\n  fn g() -> Fail { Truncated(3) }";
    let t = check("ok", ok);
    assert!(!t.contains("\"E0"), "{t}");
}

#[test]
fn a_wrong_payload_type_is_refused() {
    assert!(check("wrong", "fn g() -> Fail { Truncated(\"x\") }").contains("E0201"));
}

#[test]
fn a_payload_variant_written_bare_is_refused() {
    assert!(check("bare", "fn g() -> Fail { Truncated }").contains("carries a value"));
}

#[test]
fn a_bare_variant_called_with_a_value_is_refused() {
    assert!(check("called", "fn g() -> Fail { Empty(1) }").contains("\"E0"));
}

#[test]
fn a_match_missing_a_payload_variant_is_not_exhaustive() {
    let t = check("missing", "fn f(e: Fail) -> integer { match e { Truncated(n) => n, Empty => 0 } }");
    assert!(t.contains("E0203") && t.contains("Named"), "{t}");
}

#[test]
fn a_pattern_on_the_payload_must_cover_it() {
    let t = check("inner", "fn f(e: Fail) -> integer { match e { Truncated(0) => 0, Named(_) => 1, Empty => 2 } }");
    assert!(t.contains("E0203") && t.contains("Truncated"), "{t}");
}

#[test]
fn a_payload_enum_has_no_json_form() {
    let t = check("json", "fn f(e: Fail) -> Result<text, text> { Json.encode(e) }");
    assert!(t.contains("no JSON form"), "{t}");
}
