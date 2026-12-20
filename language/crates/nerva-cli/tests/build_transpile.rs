//! `nerva build --transpile` is reserved for the native path (RFC-014): it says so and writes nothing.
use std::process::Command;

#[test]
fn transpile_flag_is_reserved_and_writes_no_file() {
    let dir = std::env::temp_dir().join(format!("nerva-transpile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn main() needs Console { print(\"hi\") }\n}\n").unwrap();
    let fake_cargo = dir.join("cargo");
    std::fs::write(&fake_cargo, "").unwrap();
    let out = dir.join("app");
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("build").arg(&dir).arg("--transpile").env("NERVA_CARGO", &fake_cargo).arg(format!("--out={}", out.display())).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("not built yet") && !out.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
