//! `nerva build --transpile` says what the Rust backend cannot do yet, and writes no file (RFC-014).
use std::process::Command;

#[test]
fn an_unsupported_construct_exits_2_naming_it_and_writes_no_file() {
    let dir = std::env::temp_dir().join(format!("nerva-transpile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, src) in [
        ("contracts.nrv", "contract Libc {\n  fn puts(s: text) -> integer needs Native\n}\n"),
        ("syslibc.nrv", "import contracts\n\nclass SystemLibc satisfies Libc from \"libc.dylib|libc.so.6\" {\n  unsafe extern \"C\" fn puts(s: text) -> integer needs Native\n}\n"),
        ("app.nrv", "import contracts\nimport syslibc\n\ncomposition App {\n  bind Libc to SystemLibc\n  start Main.main\n}\n"),
        ("main.nrv", "import contracts\n\nclass Main {\n  fn main() needs Libc, Native {\n    let _n = Libc.puts(s: \"hi\")\n  }\n}\n"),
    ] {
        std::fs::write(dir.join(name), src).unwrap();
    }
    let fake_cargo = dir.join("cargo");
    std::fs::write(&fake_cargo, "").unwrap();
    let out = dir.join("app");
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("build").arg(&dir).arg("--transpile").env("NERVA_CARGO", &fake_cargo).arg(format!("--out={}", out.display())).output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("a foreign function at") && err.contains("without --transpile still works") && !out.exists(), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
