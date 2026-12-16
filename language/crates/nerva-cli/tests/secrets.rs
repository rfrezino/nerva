use std::process::Command;

const NERVA: &str = env!("CARGO_BIN_EXE_nerva");
const SENTINEL: &str = "hunter2-sentinel";
const CASES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases/testing");

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Failing tests that hold a secret in a record, an `each` row and a runtime error never print it.
#[test]
fn test_failures_redact_secrets() {
    for case in ["secret_in_failure_sides", "secret_in_row_binding", "secret_in_error"] {
        let dir = format!("{CASES}/{case}/input");
        for format in ["--format=json", "--format=text"] {
            let out = Command::new(NERVA).args(["test", format, &dir]).output().unwrap();
            let all = text(&out.stdout) + &text(&out.stderr);
            assert!(!all.contains(SENTINEL), "{case} {format}: {all}");
            assert!(out.status.code() == Some(1) && all.contains("FAIL") | all.contains("\"fail\""), "{case} {format}: {all}");
        }
    }
}

/// `main` returning an error that holds a secret prints `<secret>` in `nerva run` and in a built binary; explain and check stay clean.
#[test]
fn main_error_explain_and_check_never_show_the_secret() {
    let dir = std::env::temp_dir().join(format!("nerva-secrets"));
    std::fs::create_dir_all(&dir).unwrap();
    let load = format!("config_load(TextOps.lines(\"TOKEN={SENTINEL}\"), TextOps.lines(\"TOKEN:secret\"))");
    let src = format!("import std.text\n\ntype Holder {{ token: Secret }}\n\nclass Main {{\n  fn main() -> Result<unit, Holder> needs Config {{\n    match {load} {{\n      Ok(u) => Err(Holder(config_secret(\"TOKEN\"))),\n      Err(m) => Err(Holder(config_secret(\"TOKEN\"))),\n    }}\n  }}\n}}\n");
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let bin = dir.join("prog");
    let built = Command::new(NERVA).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    let runs = [Command::new(NERVA).arg("run").arg(&dir).output().unwrap(), Command::new(&bin).output().unwrap()];
    for out in runs {
        let err = text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{err}");
        assert!(err.contains("<secret>") && !err.contains(SENTINEL), "{err}");
    }
    for args in [&["explain", "Main.main", "--format=json"][..], &["check", "--format=json"][..]] {
        let out = Command::new(NERVA).arg(args[0]).arg(&dir).args(&args[1..]).output().unwrap();
        let all = text(&out.stdout) + &text(&out.stderr);
        assert!(!all.contains(SENTINEL), "{args:?}: {all}");
        assert!(out.status.success(), "{args:?}: {all}");
    }
}

mod common;
