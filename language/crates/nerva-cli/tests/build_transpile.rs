//! `nerva build --transpile` says what the Rust backend cannot do yet, and writes no file (RFC-014).
use std::process::Command;

#[test]
fn an_unsupported_construct_exits_2_naming_it_and_writes_no_file() {
    let dir = std::env::temp_dir().join(format!("nerva-transpile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn main() needs Net { tcp_serve(port: 1, handler: Main.h, limit: 1) }\n\n  fn h(line: text) -> text { line }\n}\n").unwrap();
    let fake_cargo = dir.join("cargo");
    std::fs::write(&fake_cargo, "").unwrap();
    let out = dir.join("app");
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("build").arg(&dir).arg("--transpile").env("NERVA_CARGO", &fake_cargo).arg(format!("--out={}", out.display())).output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("a call to `tcp_serve` at") && err.contains("without --transpile still works") && !out.exists(), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
