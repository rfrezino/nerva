//! `a ?? b` unwraps an Option with a default that runs only when the Option is empty.
use std::process::Command;

mod common;

const MAIN: &str = r#"class Main {
  fn first(a: Option<integer>, b: Option<integer>) -> integer { a ?? b ?? 0 }

  fn lazy(a: Option<integer>) -> integer needs Console { a ?? Main.noisy() }

  fn main() needs Console { print("ok") }

  fn noisy() -> integer needs Console {
    print("default ran")
    7
  }

  fn port(raw: text) -> integer { to_integer(raw) ?? 8080 }
}
"#;
const TESTS: &str = r#"import main

test for Main {
  test "falls back" {
    assert Main.port("x") == 8080
    assert Main.port("9") == 9
  }

  test "chains" {
    assert Main.first(None, Some(3)) == 3
    assert Main.first(None, None) == 0
  }

  test "default runs only when empty" {
    bind Console to MemConsole
    assert Main.lazy(Some(5)) == 5
    assert Main.lazy(None) == 7
  }
}
"#;

#[test]
fn coalesce_falls_back_chains_and_is_lazy() {
    let dir = std::env::temp_dir().join("nerva-coalesce");
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let nerva = env!("CARGO_BIN_EXE_nerva");
    let out = Command::new(nerva).args(["test", dir.to_str().unwrap()]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success() && text.contains("3 passed, 0 failed"), "{text}");
}
