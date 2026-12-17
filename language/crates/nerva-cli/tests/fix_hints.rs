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
fn double_question_names_unwrap_or() {
    let t = fix_of("qq", "fn f(x: Option<int>) -> int { x ?? 0 }", "E0001");
    assert!(t.contains("OptionOps.unwrap_or"), "{t}");
}
