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
    let ids = "--test=tests/main.nrv::Adds one,tests/other.nrv::Subtracts one";
    assert!(text(&nerva(&[ids, "--scope=unit"]).stdout).ends_with("2 passed, 0 failed\n"));
    assert!(text(&nerva(&[ids, "--scope=integration"]).stdout).ends_with("0 passed, 0 failed\n"));
}

#[test]
fn text_output_has_one_line_per_test_and_a_summary() {
    let out = text(&nerva(&[]).stdout);
    assert_eq!(out.lines().filter(|l| l.starts_with("PASS tests/")).count(), 4, "{out}");
    assert!(out.contains("PASS tests/main.nrv::Rows [row 2]\n"));
    assert!(out.ends_with("4 passed, 0 failed\n"));
}
