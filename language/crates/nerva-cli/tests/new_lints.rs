//! W0717 (unreachable match arm), W0718 (unused parameter of a private function) and W0719 (a name hides an earlier one).
use std::process::Command;

fn warnings(tag: &str, body: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-new-lints-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), format!("class Main {{\n  {body}\n}}\n")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", dir.to_str().unwrap(), "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn arm_after_catch_all_is_unreachable() {
    let t = warnings("arm", "fn f(o: Option<integer>) -> integer { match o { Some(v) => v, _ => 0, None => 1 } }");
    assert!(t.contains("W0717"), "{t}");
}

#[test]
fn exhaustive_match_is_quiet() {
    let t = warnings("ok", "fn f(o: Option<integer>) -> integer { match o { Some(v) => v, None => 1 } }");
    assert!(!t.contains("W0717"), "{t}");
}

#[test]
fn unused_private_parameter_is_reported_public_is_not() {
    let t = warnings("param", "private fn g(a: integer, b: integer) -> integer { a }\n  fn h(a: integer, b: integer) -> integer { a }");
    assert!(t.matches("W0718").count() == 1 && t.contains("`b`"), "{t}");
}

#[test]
fn let_hiding_a_parameter_is_reported() {
    let t = warnings("shadow", "fn f(n: integer) -> integer { let n = n + 1\n    n }");
    assert!(t.contains("W0719"), "{t}");
}

fn project(tag: &str, src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-names-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    dir
}

const CAMEL: &str = "class Main {\n  fn AddTodo(n: integer) -> integer { n + 1 }\n\n  fn doubleIt(n: integer) -> integer { Main.AddTodo(n) * 2 }\n}\n";

#[test]
fn check_renames_functions_to_snake_case_and_their_calls() {
    let dir = project("write", CAMEL);
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", dir.to_str().unwrap()]).output().unwrap();
    let after = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(after.contains("fn add_todo") && after.contains("fn double_it") && after.contains("Main.add_todo(n)"), "{after}");
    assert!(!after.contains("AddTodo") && !after.contains("doubleIt"), "{after}");
}

#[test]
fn read_only_check_only_warns_about_names() {
    let dir = project("ro", CAMEL);
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let after = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(after, CAMEL);
    assert!(String::from_utf8_lossy(&out.stdout).contains("W0720"));
}

#[test]
fn snake_case_conversion() {
    for (a, b) in [("AddTodo", "add_todo"), ("doubleIt", "double_it"), ("parseHTTPResponse", "parse_http_response"), ("getID2", "get_id2"), ("_Hidden", "_hidden")] {
        assert_eq!(nerva_check::snake_case(a), b);
    }
}
