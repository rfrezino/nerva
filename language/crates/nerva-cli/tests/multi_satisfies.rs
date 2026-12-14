use std::process::Command;

const NERVA: &str = env!("CARGO_BIN_EXE_nerva");

/// A class satisfying two contracts gives the same output under `nerva run` and in a built binary.
#[test]
fn one_class_for_two_contracts_runs_the_same_in_both_modes() {
    let dir = std::env::temp_dir().join(format!("nerva-multi-satisfies-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("contracts.nrv"), "contract A {\n  fn a() -> integer\n}\n\ncontract B {\n  fn b() -> integer\n}\n").unwrap();
    let src = "import contracts\n\nclass Both satisfies A, B {\n  fn a() -> integer { 1 }\n  fn b() -> integer { 2 }\n}\n\nclass Main {\n  fn show() -> integer needs A, B, Console {\n    print(to_text(A.a() + B.b()))\n    0\n  }\n}\n\ncomposition App {\n  bind A to Both\n  bind B to Both\n  start Main.show\n}\n";
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let bin = dir.join("prog");
    let built = Command::new(NERVA).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let run = Command::new(NERVA).arg("run").arg(&dir).output().unwrap();
    let exe = Command::new(&bin).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "3\n", "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!((run.stdout, run.status.code()), (exe.stdout, exe.status.code()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Binding a capability in an application stops `run` and `build` with E0607 (not E0102).
#[test]
fn an_application_that_binds_a_capability_is_rejected_by_run_and_build() {
    let dir = std::env::temp_dir().join(format!("nerva-cap-bind-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = "contract Logger {\n  fn log(t: text) -> unit\n}\n\nclass Quiet satisfies Logger {\n  fn log(t: text) -> unit { () }\n}\n\ncomposition App {\n  bind Console to Quiet\n}\n";
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let out = dir.join("prog");
    for cmd in [vec!["run".to_string()], vec!["build".to_string(), format!("--out={}", out.display())]] {
        let o = Command::new(NERVA).args(&cmd).arg(&dir).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(!o.status.success() && err.contains("E0607") && !err.contains("E0102"), "{cmd:?}: {err}");
    }
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
