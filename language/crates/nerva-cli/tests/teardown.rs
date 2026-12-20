//! `teardown { }` in a `test for` block (RFC-057): it runs after every test of the block, also after a failing one,
//! and sees the names `setup` made. A test double cannot be seen once the test is over, so the teardown here calls
//! libc `puts` (a real `Native` call) and the output of `nerva test` is the witness.
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

fn project(name: &str, test_file: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("tests")).unwrap();
    std::fs::write(d.join("contracts.nrv"), "contract Libc {\n  fn puts(s: text) -> integer needs Native\n}\n").unwrap();
    std::fs::write(d.join("syslibc.nrv"), "import contracts\n\nclass SystemLibc satisfies Libc from \"libc.dylib|libc.so.6\" {\n  unsafe extern \"C\" fn puts(s: text) -> integer needs Native\n}\n").unwrap();
    std::fs::write(d.join("main.nrv"), "class Main {\n  fn inc(n: integer) -> integer { n + 1 }\n}\n").unwrap();
    std::fs::write(d.join("tests/main.nrvt"), test_file).unwrap();
    d
}

const TESTS: &str = r#"import main
import contracts
import syslibc

test for Main {
  setup {
    bind Native to RealNative
    bind Libc to SystemLibc
    let base = 10
  }

  teardown {
    Libc.puts("cleanup " + to_text(base))
  }

  test "passes" {
    assert Main.inc(1) == 2
  }

  test "fails" {
    assert Main.inc(1) == 3
  }
}
"#;

#[test]
fn the_teardown_runs_after_a_passing_and_after_a_failing_test() {
    let d = project("teardown", TESTS);
    let out = Command::new(BIN).args(["test", d.to_str().unwrap()]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("1 passed, 1 failed"), "{text}");
    assert_eq!(text.matches("cleanup 10").count(), 2, "{text}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_teardown_is_formatted_between_setup_and_the_tests() {
    let d = project("teardown-fmt", &TESTS.replace("  teardown {\n    Libc.puts(\"cleanup \" + to_text(base))\n  }\n", "  teardown { Libc.puts(\"cleanup \" + to_text(base)) }\n"));
    let out = Command::new(BIN).args(["check", d.to_str().unwrap()]).output().unwrap();
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let src = std::fs::read_to_string(d.join("tests/main.nrvt")).unwrap();
    assert!(src.contains("  }\n\n  teardown {\n    Libc.puts(\"cleanup \" + to_text(base))\n  }\n\n  test \"passes\""), "{src}");
    let _ = std::fs::remove_dir_all(&d);
}
