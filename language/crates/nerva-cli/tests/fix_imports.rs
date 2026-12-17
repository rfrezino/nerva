//! `nerva check` and `nerva build` write the imports the compiler already names (RFC-048): `import M` for a name defined in one
//! other module, and removal of an import that is never used. `--read-only` and `--dry-run` write nothing; a usecase is never
//! given an `import infra...`.
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

fn project(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-fix-imports-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, text) in files {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

const MAIN: &str = "import std.list\n\nclass Calc {\n  fn show(x: text) -> text { TextOps.upper(x) }\n}\n";

#[test]
fn check_adds_a_missing_import_and_drops_an_unused_one() {
    let dir = project("fix", &[("main.nrv", MAIN)]);
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap()]).output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{err}");
    assert!(err.contains("imports: main.nrv: -std.list +std.text"), "{err}");
    let src = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    assert!(src.starts_with("import std.text\n") && !src.contains("std.list"), "{src}");
    // a second run has nothing left to fix
    let again = Command::new(BIN).args(["check", dir.to_str().unwrap()]).output().unwrap();
    assert!(again.status.success() && !String::from_utf8_lossy(&again.stderr).contains("imports:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_fixes_them_too_and_read_only_and_dry_run_write_nothing() {
    let dir = project("modes", &[("main.nrv", MAIN)]);
    for flag in ["--read-only", "--dry-run"] {
        let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), flag]).output().unwrap();
        assert!(!o.status.success(), "{flag} still reports the missing import");
        assert_eq!(std::fs::read_to_string(dir.join("main.nrv")).unwrap(), MAIN, "{flag}");
    }
    let out = dir.join("app");
    let o = Command::new(BIN).args(["build", dir.to_str().unwrap(), &format!("--out={}", out.display())]).output().unwrap();
    // `build` has no `main`, so only the import fix matters here
    let src = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    assert!(src.contains("import std.text") && !src.contains("std.list"), "{src} {}", String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_usecase_is_not_given_an_infra_import() {
    let dir = project(
        "layer",
        &[
            ("infra/store.nrv", "infra Store \"s\" satisfies Reader {\n  fn read() -> text { \"x\" }\n}\n"),
            ("usecase/reader.nrv", "contract Reader {\n  fn read() -> text\n}\n"),
            ("usecase/use.nrv", "import usecase.reader\n\nusecase Use \"u\" {\n  fn run() -> text { Store.read() }\n}\n"),
        ],
    );
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap()]).output().unwrap();
    let src = std::fs::read_to_string(dir.join("usecase/use.nrv")).unwrap();
    assert!(!src.contains("import infra"), "{src}");
    assert!(!o.status.success());
    let _ = std::fs::remove_dir_all(&dir);
}
