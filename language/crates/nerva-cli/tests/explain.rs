use std::process::{Command, Output};

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases/structure/explain_function/input");

fn explain(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).arg("explain").arg(PROJECT).args(args).output().unwrap()
}

#[test]
fn text_mode_answers_where_who_what_tests_and_what_to_run() {
    let out = explain(&["Main.inc"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    for want in ["Main.inc (function) main.nrv:2:6", "signature: (n: integer) -> integer", "callers: Main.twice", "tests declared (1):", "run: nerva test <path> --affected --changed=Main.inc"] {
        assert!(text.contains(want), "missing `{want}` in\n{text}");
    }
}

#[test]
fn unknown_symbol_exits_1() {
    let out = explain(&["Nope"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no function or class named Nope"));
}

#[test]
fn reaching_tests_include_the_declared_ones() {
    // every test of this project names its function with `test fn`; a bare `test` is declared for the whole class
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases/structure/explain_function/input");
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["explain", dir, "Main.inc", "--format=json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let ids = |k: &str| v["result"]["tests"][k].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let reaching = ids("reaching");
    assert!(!ids("declared").is_empty() && ids("declared").iter().all(|d| reaching.contains(d)));
}

#[test]
fn covering_is_the_intersection_of_declared_and_reaching() {
    let out = explain(&["Main.inc", "--format=json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let ids = |k: &str| v["result"]["tests"][k].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (declared, reaching, covering) = (ids("declared"), ids("reaching"), ids("covering"));
    assert!(!covering.is_empty());
    assert!(covering.iter().all(|c| declared.contains(c) && reaching.contains(c)), "covering must be in both");
    // a reaching test of a caller is not declared, so it does not cover
    assert!(reaching.iter().any(|r| !covering.contains(r)));
    let text = String::from_utf8_lossy(&explain(&["Main.inc"]).stdout).into_owned();
    assert!(text.contains(&format!("tests covering ({}):", covering.len())), "{text}");
}

mod common;
