//! Test files use the `.nrvt` suffix under `tests/` (ADR 0010): loaded like `.nrv`, E0713 for a `.nrv` there.
use std::path::Path;
use std::process::{Command, Output};

const MAIN: &str = "class Main {\n  fn one() -> integer { 1 }\n}\n";
const TEST: &str = "import main\n\ntest for Main {\n  test \"one\" {\n    assert Main.one() == 1\n  }\n}\n";

fn project(name: &str, test_file: &str, test_src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-nrvt-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join(test_file), test_src).unwrap();
    dir
}

fn nerva(args: &[&str], path: &Path) -> (Output, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(path).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (o, text)
}

#[test]
fn an_nrvt_file_is_loaded_and_run() {
    let dir = project("run", "tests/main.nrvt", TEST);
    let (_, text) = nerva(&["test"], &dir);
    let (_, single) = nerva(&["check", "--read-only"], &dir.join("tests/main.nrvt"));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("1 passed, 0 failed"), "{text}");
    assert!(!single.contains("E0703"), "{single}");
}

#[test]
fn an_nrv_file_under_tests_is_e0713() {
    let dir = project("e0713", "tests/main.nrv", TEST);
    let (_, text) = nerva(&["check", "--read-only"], &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("E0713") && text.contains("tests/main.nrvt"), "{text}");
}

#[test]
fn an_nrvt_outside_tests_is_e0703() {
    let dir = project("e0703", "spec.nrvt", TEST);
    let (_, text) = nerva(&["check", "--read-only"], &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("E0703") && text.contains("tests/main.nrvt"), "{text}");
}

#[test]
fn check_formats_an_nrvt_file() {
    let messy = TEST.replace("  test \"one\"", "        test \"one\"");
    let dir = project("fmt", "tests/main.nrvt", &messy);
    let _ = nerva(&["check"], &dir);
    let after = std::fs::read_to_string(dir.join("tests/main.nrvt")).unwrap();
    let left: Vec<_> = std::fs::read_dir(dir.join("tests")).unwrap().flatten().collect();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(after, TEST);
    assert_eq!(left.len(), 1, "temp file left behind");
}
