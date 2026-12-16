//! RFC-012: the type a `spawn` returns is `Handle<T>`, so `Task` is free for a program's own type.
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

fn check(src: &str, tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-handle-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_program_can_name_its_own_type_task() {
    let out = check("type Task { title: text }\n\nclass Lab {\n  fn title(t: Task) -> text { t.title }\n}\n", "task");
    assert!(!out.contains("E0103"), "{out}");
}

#[test]
fn handle_is_the_reserved_name() {
    let out = check("type Handle { title: text }\n\nclass Lab {\n  fn f() -> integer { 1 }\n}\n", "reserved");
    assert!(out.contains("E0103"), "{out}");
}

#[test]
fn the_integer_total_and_next_id_do_not_ask_for_a_domain_type() {
    let out = check("type Stats { total: integer, next_id: integer, id: integer }\n\nclass Lab {\n  fn f() -> integer { 1 }\n}\n", "r0701");
    assert!(out.matches("R0701").count() == 1 && out.contains("`id`"), "{out}");
}
