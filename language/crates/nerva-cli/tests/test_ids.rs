use std::process::{Command, Output};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases/testing/test_ids/input");

fn nerva(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).arg("test").args(args).arg(DIR).output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn unknown_test_id_exits_2() {
    let out = nerva(&["--test=nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("unknown test id `nope`"));
}

#[test]
fn test_flag_intersects_with_scope() {
    let ids = "--test=tests/main.nrvt::Adds one,tests/other.nrvt::Subtracts one";
    assert!(text(&nerva(&[ids, "--scope=unit"]).stdout).ends_with("2 passed, 0 failed\n"));
    assert!(text(&nerva(&[ids, "--scope=integration"]).stdout).ends_with("0 passed, 0 failed\n"));
}

#[test]
fn text_output_has_one_line_per_test_and_a_summary() {
    let out = text(&nerva(&[]).stdout);
    assert_eq!(out.lines().filter(|l| l.starts_with("PASS tests/")).count(), 4, "{out}");
    assert!(out.contains("PASS tests/main.nrvt::Rows [row 2]\n"));
    assert!(out.ends_with("4 passed, 0 failed\n"));
}

#[test]
fn an_id_containing_a_comma_is_selected_whole_and_json_items_works() {
    let dir = std::env::temp_dir().join(format!("nerva-comma"));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), "import std.json\n\nclass Main {\n  fn n(doc: text) -> integer { count(Json.items(doc)) }\n}\n").unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), "import main\nimport std.json\n\ntest for Main {\n  test \"Counts, then more\" {\n    assert Main.n(\"[1,{\\\"k\\\":2}]\") == 2\n    assert Json.valid(\"[]\")\n  }\n}\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("test").arg(&dir).arg("--test=tests/main.nrvt::Counts, then more").output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text(&out.stdout).ends_with("1 passed, 0 failed\n"), "{} {}", text(&out.stdout), text(&out.stderr));
}

mod common;
