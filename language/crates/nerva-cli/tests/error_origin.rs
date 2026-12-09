use std::process::Command;

const NERVA: &str = env!("CARGO_BIN_EXE_nerva");

/// `nerva run` and a built binary print the same origin trail for an `Err` that `main` returns.
#[test]
fn main_error_prints_its_origin_trail_when_run_and_when_built() {
    let dir = std::env::temp_dir().join(format!("nerva-error-origin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = "class Main {\n  fn leaf(n: integer) -> Result<integer, text> { Err(\"bad input\") }\n\n  fn mid(n: integer) -> Result<integer, text> {\n    let v = Main.leaf(n)?\n    Ok(v + 1)\n  }\n\n  fn main() -> Result<integer, text> {\n    let v = Main.mid(1)?\n    Ok(v)\n  }\n}\n";
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let bin = dir.join("prog");
    let built = Command::new(NERVA).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let outs = [Command::new(NERVA).arg("run").arg(&dir).output().unwrap(), Command::new(&bin).output().unwrap()];
    let errs: Vec<String> = outs
        .iter()
        .map(|o| {
            assert_eq!(o.status.code(), Some(1));
            String::from_utf8_lossy(&o.stderr).into_owned()
        })
        .collect();
    assert!(errs[0].contains("runtime error: main returned an error: Str(\"bad input\")"), "{}", errs[0]);
    assert!(errs[0].contains("created at main.nrv:2:") && errs[0].contains("in Main.leaf"), "{}", errs[0]);
    assert_eq!(errs[0].matches("propagated by ? in").count(), 2, "{}", errs[0]);
    assert_eq!(errs[0], errs[1]);
}
