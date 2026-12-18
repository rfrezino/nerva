//! Type-mismatch and indexing diagnostics name the fix.
use std::process::Command;

fn fix_of(tag: &str, body: &str, code: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-fix-hints-{}-{}", "tmp", tag));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), format!("class Main {{\n  {body}\n}}\n")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva"))
        .args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let found = v.to_string();
    assert!(found.contains(code), "{found}");
    found
}

#[test]
fn option_for_value_names_match() {
    let t = fix_of("opt", "fn f(xs: List<text>) -> text { get(xs, 0) }", "E0201");
    assert!(t.contains("suggested_fix") && t.contains("`match`"), "{t}");
}

#[test]
fn bool_for_text_names_if() {
    let t = fix_of("bool", "fn f(b: bool) -> text { b }", "E0201");
    assert!(t.contains("if b"), "{t}");
}

#[test]
fn indexing_names_get() {
    let t = fix_of("idx", "fn f(xs: List<text>) -> text { xs[0] }", "E0001");
    assert!(t.contains("get(xs, i)"), "{t}");
}

mod common;

#[test]
fn coalesce_on_a_non_option_says_so() {
    let t = fix_of("qq", "fn f(x: integer) -> integer { x ?? 0 }", "E0201");
    assert!(t.contains("needs an Option"), "{t}");
}

#[test]
fn wrong_double_names_its_capability() {
    let dir = std::env::temp_dir().join("nerva-fix-hints-bind");
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn one() -> int { 1 }\n}\n").unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), "import main\n\ntest \"t\" {\n  bind Clock to FixedToken(\"aa\")\n  assert Main.one() == 1\n}\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva"))
        .args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let t = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(t.contains("E0402") && t.contains("bind Crypto to FixedToken(...)"), "{t}");
}

#[test]
fn unbound_contract_lists_its_implementations() {
    let dir = std::env::temp_dir().join("nerva-fix-hints-impls");
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("main.nrv"),
        "contract Store {\n  fn get() -> int\n}\n\ninfra MemStore satisfies Store {\n  fn get() -> int { 1 }\n}\n\nclass Main {\n  fn one() -> int needs Store { Store.get() }\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), "import main\n\ntest \"t\" {\n  assert Main.one() == 1\n}\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva"))
        .args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let t = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(t.contains("E0401") && t.contains("can bind to: MemStore"), "{t}");
}
