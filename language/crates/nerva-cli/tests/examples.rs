use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples/words");
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(dir).output().unwrap()
}

#[test]
fn words_app_prints_one_word_per_line() {
    let out = nerva(&["run"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let lines: Vec<String> = String::from_utf8(out.stdout).unwrap().lines().map(String::from).collect();
    assert_eq!(lines, ["the", "quick", "brown", "fox", "jumps", "over", "the", "lazy", "dog"]);
}

#[test]
fn words_app_tests_pass() {
    let out = nerva(&["test", "--format=json"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
}

fn billing(args: &[&str]) -> std::process::Output {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples/billing");
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(dir).output().unwrap()
}

#[test]
fn billing_app_runs_through_its_composition_root() {
    let out = billing(&["run"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let lines: Vec<String> = String::from_utf8(out.stdout).unwrap().lines().map(String::from).collect();
    assert_eq!(lines, ["saved invoice, cents: 1500", "stored invoices: 1"]);
}

#[test]
fn billing_app_checks_and_tests_clean() {
    assert!(billing(&["check"]).status.success());
    assert!(billing(&["test"]).status.success());
}

fn shared_log(args: &[&str]) -> std::process::Output {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples/shared_log");
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(dir).output().unwrap()
}

/// Four writers and a reader share one real file under a lock; no line may be lost, on any run.
#[test]
fn shared_log_app_loses_no_lines() {
    for _ in 0..10 {
        let out = shared_log(&["run"]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "lines written: 100");
    }
}

#[test]
fn shared_log_app_tests_pass() {
    assert!(shared_log(&["test"]).status.success());
}

/// Runs eight tasks that each hold a lock for 150 ms, once with a Mutex and once with a RwLock read lock,
/// and returns how long each run took.
fn timed(kind: &str, ty: &str, make: &str, with: &str) -> std::time::Duration {
    let dir = std::env::temp_dir().join(format!("nerva-lock-{kind}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let slow = format!("class Slow {{\n  fn hold(lock: {ty}, ms: integer) -> unit needs Clock {{\n    {with} lock {{ pause(ms) }}\n  }}\n}}\n");
    let main = format!("import slow\n\nclass Main {{\n  fn main() -> unit needs Clock {{\n    let lock = {make}()\n    scope {{\n      for n in range(8) {{\n        spawn Slow.hold(lock, 150)\n      }}\n    }}\n  }}\n}}\n");
    std::fs::write(dir.join("slow.nrv"), slow).unwrap();
    std::fs::write(dir.join("main.nrv"), main).unwrap();
    let start = std::time::Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("run").arg(&dir).output().unwrap();
    let took = start.elapsed();
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    took
}

/// Many readers may hold a read lock at once; a Mutex makes them take turns.
#[test]
fn read_locks_let_readers_run_together() {
    let exclusive = timed("mutex", "Mutex", "mutex", "with");
    let shared = timed("rwlock", "RwLock", "rwlock", "with read");
    eprintln!("mutex {exclusive:?}, rwlock read {shared:?}");
    assert!(exclusive.as_millis() >= 1200, "a Mutex serializes eight 150 ms holders, took {exclusive:?}");
    assert!(shared * 2 < exclusive, "read locks should overlap: rwlock {shared:?} vs mutex {exclusive:?}");
}

#[test]
fn native_example_calls_libc_through_a_contract() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples/native");
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(dir).output().unwrap();
    let out = run(&["run"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "length of hello: 5\nmagnitude of -42: 42\n");
    assert!(run(&["test"]).status.success());
}

#[test]
fn mysql_package_checks_and_tests_against_the_real_client_library() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/mysql");
    let run = |c: &str| Command::new(env!("CARGO_BIN_EXE_nerva")).args([c]).arg(dir).output().unwrap();
    assert!(run("check").status.success());
    // needs libmysqlclient at the path named in the package (macOS Homebrew mysql-client)
    assert!(run("test").status.success());
}

#[test]
fn items_api_checks_and_its_pure_tests_pass_without_a_database() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples/items_api");
    let run = |c: &str| Command::new(env!("CARGO_BIN_EXE_nerva")).args([c, "--category=pure", "--format=json"]).arg(dir).output().unwrap();
    assert!(run("check").status.success());
    let out = run("test");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    assert_eq!(String::from_utf8_lossy(&out.stdout).matches("\"pass\"").count(), 9);
}

/// `nerva test` derives each test's scope from its `test for` target and what it calls (ADR 0007).
#[test]
fn tests_report_unit_integration_and_acceptance_scopes() {
    let scope = |example: &str, name: &str| {
        let dir = format!("{}/../../../examples/{example}", env!("CARGO_MANIFEST_DIR"));
        let out = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["test", "--format=json"]).arg(dir).output().unwrap();
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        v["result"].as_array().unwrap().iter().find(|r| r["name"] == name).unwrap()["scope"].as_str().unwrap().to_string()
    };
    assert_eq!(scope("billing", "Creates invoice with the fixed repository"), "acceptance");
    assert_eq!(scope("shared_log", "Appends lines in order"), "unit");
    assert_eq!(scope("shared_log", "Concurrent writers lose no lines"), "integration");
}

/// `nerva build` writes one executable that runs the same program without the CLI or the source tree.
#[test]
fn built_binary_runs_like_the_interpreter() {
    let dir = std::env::temp_dir().join(format!("nerva-build-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("native-app");
    let nerva = env!("CARGO_BIN_EXE_nerva");
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/native");
    let run = |cmd: &mut std::process::Command| String::from_utf8(cmd.output().unwrap().stdout).unwrap();
    let interpreted = run(std::process::Command::new(nerva).arg("run").arg(&src));
    assert!(std::process::Command::new(nerva).arg("build").arg(&src).arg(format!("--out={}", out.display())).status().unwrap().success());
    let built = run(std::process::Command::new(&out).current_dir(&dir));
    assert!(!built.is_empty());
    assert_eq!(built, interpreted);
    std::fs::remove_dir_all(&dir).ok();
}

/// RFC-038 loose end: a composition with a host prints the same bytes interpreted and built (billing needs no network or database).
#[test]
fn built_billing_composition_matches_the_interpreter() {
    let dir = std::env::temp_dir().join(format!("nerva-build-billing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("billing-app");
    let interpreted = billing(&["run"]);
    assert!(billing(&["build", &format!("--out={}", out.display())]).status.success());
    let built = std::process::Command::new(&out).current_dir(&dir).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    assert_eq!(built.stdout, interpreted.stdout);
    assert_eq!(built.stderr, interpreted.stderr);
    std::fs::remove_dir_all(&dir).ok();
}

/// `nerva package` writes a reproducible archive of the sources without tests, and fails without a manifest.
#[test]
fn package_archive_is_reproducible_and_leaves_tests_out() {
    let dir = std::env::temp_dir().join(format!("nerva-pkg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let nerva = env!("CARGO_BIN_EXE_nerva");
    let pkg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/mysql");
    let package = |name: &str| {
        let out = dir.join(name);
        let r = std::process::Command::new(nerva).arg("package").arg(&pkg).arg(format!("--out={}", out.display())).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        std::fs::read(&out).unwrap()
    };
    let (a, b) = (package("a.nrvpkg"), package("b.nrvpkg"));
    assert_eq!(a, b);
    let mut names = vec![];
    for e in tar::Archive::new(flate2::read::GzDecoder::new(&a[..])).entries().unwrap() {
        names.push(e.unwrap().path().unwrap().to_string_lossy().into_owned());
    }
    assert!(names.contains(&"mysql-0.1.0/nerva.toml".to_string()) && names.iter().any(|n| n.ends_with("README.md")));
    assert!(names.iter().all(|n| !n.contains("/tests/")));
    let hello = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/hello");
    assert!(!std::process::Command::new(nerva).arg("package").arg(hello).status().unwrap().success());
    std::fs::remove_dir_all(&dir).ok();
}
