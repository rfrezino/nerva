use std::process::Command;

const NERVA: &str = env!("CARGO_BIN_EXE_nerva");

/// `nerva run` and a built binary print the same `runtime error[<kind>]` line and exit 1.
#[test]
fn overflow_reports_its_kind_when_run_and_when_built() {
    let dir = std::env::temp_dir().join(format!("nerva-error-kinds-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn main() -> integer { 9223372036854775807 + 1 }\n}\n").unwrap();
    let bin = dir.join("prog");
    let built = Command::new(NERVA).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let outs = [Command::new(NERVA).arg("run").arg(&dir).output().unwrap(), Command::new(&bin).output().unwrap()];
    for out in outs {
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("runtime error[overflow]: integer overflow"), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
