//! `to`, `start` and `scope` are keywords only where the grammar uses them; anywhere else they are ordinary names.
use std::process::Command;

#[test]
fn to_start_and_scope_are_legal_names() {
    let dir = std::env::temp_dir().join("nerva-contextual-words");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("main.nrv"),
        r#"class Main {
  fn span(from: integer, to: integer) -> integer {
    to - from
  }

  fn width(scope: integer) -> integer {
    let start = 2
    scope + start
  }
}
"#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", dir.to_str().unwrap()]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{text}");
}
