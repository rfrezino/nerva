use std::process::{Command, Output};

const COREUTILS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples/coreutils");

fn explain(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).arg("explain").arg(COREUTILS).args(args).output().unwrap()
}

#[test]
fn text_mode_answers_where_who_what_tests_and_what_to_run() {
    let out = explain(&["Cat.run"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    for want in ["Cat.run (function) utils/cat.nrv:12:6", "signature: (args: List<text>) -> integer needs Filesystem, Console", "callers: Readers.run", "tests declared (5):", "run: nerva test <path> --affected --changed=Cat.run"] {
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
    let out = explain(&["Cat.run", "--format=json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let ids = |k: &str| v["result"]["tests"][k].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (declared, reaching, covering) = (ids("declared"), ids("reaching"), ids("covering"));
    assert!(!covering.is_empty());
    assert!(covering.iter().all(|c| declared.contains(c) && reaching.contains(c)), "covering must be in both");
    // a declared test that only exercises a helper never reaches `Cat.run`; a reaching test of a caller is not declared
    assert!(declared.iter().any(|d| !covering.contains(d)) && reaching.iter().any(|r| !covering.contains(r)));
    assert!(!covering.iter().any(|c| c.ends_with("No options means plain")));
    let text = String::from_utf8_lossy(&explain(&["Cat.run"]).stdout).into_owned();
    assert!(text.contains(&format!("tests covering ({}):", covering.len())), "{text}");
}

mod common;
