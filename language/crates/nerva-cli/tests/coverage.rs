//! `nerva test --coverage` (RFC-031): the three metrics, the threshold, the JSON shape and the filters.
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_nerva");
const SHAPE: &str = r#"class Shape {
  fn sign(n: integer) -> text {
    if n > 0 {
      "plus"
    } else {
      "minus"
    }
  }

  fn word(n: integer) -> text {
    match n {
      1 => "one",
      2 => "two",
      _ => "many",
    }
  }

  fn unused() -> integer {
    let a = 1
    a + 1
  }

  fn side() -> integer { 5 }

  fn spawned() -> integer {
    scope {
      let t = spawn Shape.side()
      join(t)
    }
  }
}
"#;
const TESTS: &str = r#"import shape

test for Shape {
  test "Plus" {
    assert Shape.sign(1) == "plus"
  }

  test "One and two" {
    assert Shape.word(1) == "one"
    assert Shape.word(2) == "two"
  }

  test "Spawned" {
    assert Shape.spawned() == 5
  }
}
"#;

fn project() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0); // tests run in parallel: one directory each
    let d = std::env::temp_dir().join(format!("nerva-coverage-{}-{}", "tmp", N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("tests")).unwrap();
    std::fs::write(d.join("shape.nrv"), SHAPE).unwrap();
    std::fs::write(d.join("tests/shape.nrvt"), TESTS).unwrap();
    d
}

fn run(extra: &[&str]) -> Output {
    let d = project();
    Command::new(BIN).arg("test").arg(&d).args(extra).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn reports_the_three_metrics_and_what_was_missed() {
    let o = run(&["--coverage"]);
    assert_eq!(o.status.code(), Some(0));
    let s = out(&o);
    // a function reached only through `spawn` counts as covered: 4 of 5
    assert!(s.contains("coverage: functions 4/5 (80.0%), branches 3/5 (60.0%), statements 1/2 (50.0%)"), "{s}");
    assert!(s.contains("uncovered: shape.nrv:5:12 branch, shape.nrv:14:7 branch, shape.nrv:18 fn Shape.unused, shape.nrv:19:9 statement"), "{s}");
}

#[test]
fn threshold_fails_with_exit_1_and_a_stderr_line() {
    let o = run(&["--coverage=100"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("coverage: functions 80.0% is under 100%"));
    assert_eq!(run(&["--coverage=50"]).status.code(), Some(0));
}

#[test]
fn a_bad_threshold_is_a_usage_error() {
    for bad in ["--coverage=abc", "--coverage=101"] {
        assert_eq!(run(&[bad]).status.code(), Some(2), "{bad}");
    }
}

#[test]
fn json_wraps_tests_and_coverage() {
    let o = run(&["--coverage", "--format=json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["result"]["tests"].as_array().unwrap().len(), 3);
    assert_eq!(v["result"]["coverage"]["functions"]["hit"], 4);
    assert_eq!(v["result"]["coverage"]["files"][0]["uncovered"][2]["name"], "Shape.unused");
    let plain: serde_json::Value = serde_json::from_slice(&run(&["--format=json"]).stdout).unwrap();
    assert!(plain["result"].is_array());
}

#[test]
fn a_test_subset_covers_less() {
    let o = run(&["--coverage", "--test=tests/shape.nrvt::Plus"]);
    assert!(out(&o).contains("functions 1/5"), "{}", out(&o));
}

#[test]
fn uncovered_fn_needing_a_capability_with_a_double_is_not_labelled() {
    let d = project();
    std::fs::write(d.join("wire.nrv"), "class Wire {\n  fn net() needs Process { }\n  fn say() needs Console { }\n}\n").unwrap();
    let s = out(&Command::new(BIN).arg("test").arg(&d).arg("--coverage").output().unwrap());
    // every built-in capability has a double now (`FixedProcess` was the last), so the label stays only for a future one
    assert!(s.contains("wire.nrv:2 fn Wire.net"), "{s}");
    assert!(!s.contains("no test double"), "{s}");
    assert!(s.contains("wire.nrv:3 fn Wire.say,") || s.contains("wire.nrv:3 fn Wire.say\n") || s.ends_with("wire.nrv:3 fn Wire.say\n"), "{s}");
}

mod common;

#[test]
fn a_plain_run_ends_with_the_summary_and_notes_the_misses_on_stderr() {
    let o = run(&[]);
    let (so, se) = (out(&o), String::from_utf8_lossy(&o.stderr).into_owned());
    assert!(so.ends_with("3 passed, 0 failed\n"), "{so}");
    assert!(!so.contains("coverage:"), "stdout is the results only: {so}");
    assert!(se.contains("coverage: functions 4/5 (80.0%), branches 3/5 (60.0%), statements 1/2 (50.0%)"), "{se}");
    assert!(se.contains("uncovered: shape.nrv:5:12 branch"), "{se}");
    assert!(!se.contains("  shape.nrv  functions"), "no per-file lines unless asked: {se}");
    // a filtered run skips tests on purpose, so its misses say nothing
    let filtered = run(&["--category=pure"]);
    assert!(!String::from_utf8_lossy(&filtered.stderr).contains("coverage:"));
}
