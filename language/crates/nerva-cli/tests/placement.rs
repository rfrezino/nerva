//! RFC-038 D8: `nerva check` moves a file that holds a `usecase` into `usecase/`, rewrites its importers and the
//! mirrored test path, and writes only if the whole project still checks clean.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-placement-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(dir: &Path, files: &[(&str, &str)]) {
    for (n, t) in files {
        let p = dir.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
}

/// Every file with its text and mtime, to prove a run wrote nothing.
fn tree(dir: &Path) -> BTreeMap<String, (String, std::time::SystemTime)> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, (String, std::time::SystemTime)>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                let name = p.strip_prefix(base).unwrap().to_string_lossy().into_owned();
                out.insert(name, (std::fs::read_to_string(&p).unwrap(), std::fs::metadata(&p).unwrap().modified().unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn texts(dir: &Path) -> BTreeMap<String, String> {
    tree(dir).into_iter().map(|(k, v)| (k, v.0)).collect()
}

const GREET: &str = "usecase Greet \"Greets\" {\n\n  fn run(n: integer) -> integer { n + 1 }\n\n}\n";
const MAIN: &str = "import misc.greet\n\nclass Main {\n\n  fn main() needs Console { print(to_text(Greet.run(1))) }\n\n}\n";
const TEST: &str = "import misc.greet\n\ntest for Greet {\n  test \"adds one\" {\n    assert Greet.run(1) == 2\n  }\n}\n";

fn project(name: &str) -> PathBuf {
    let d = tmp(name);
    put(&d, &[("misc/greet.nrv", GREET), ("composition/main.nrv", MAIN), ("tests/misc/greet.nrvt", TEST)]);
    d
}

fn stderr(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn a_misplaced_usecase_moves_with_its_importers_and_its_mirrored_test() {
    let d = project("move");
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("moved: misc/greet.nrv -> usecase/misc/greet.nrv"), "{}", stderr(&out));
    let t = texts(&d);
    assert_eq!(t.keys().map(String::as_str).collect::<Vec<_>>(), ["composition/main.nrv", "tests/usecase/misc/greet.nrvt", "usecase/misc/greet.nrv"]);
    assert!(t["composition/main.nrv"].starts_with("import usecase.misc.greet\n") && t["tests/usecase/misc/greet.nrvt"].starts_with("import usecase.misc.greet\n"));
    assert!(!d.join("misc").exists() && !d.join("tests/misc").exists(), "emptied folders are removed");
    let test = nerva(&["test", d.to_str().unwrap()]);
    assert!(test.status.success(), "{}", stderr(&test));
    assert_eq!(String::from_utf8_lossy(&nerva(&["run", d.to_str().unwrap()]).stdout), "2\n");
}

#[test]
fn a_second_check_writes_nothing() {
    let d = project("idempotent");
    assert!(nerva(&["check", d.to_str().unwrap()]).status.success());
    let before = tree(&d);
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(out.status.success() && !stderr(&out).contains("moved:"), "{}", stderr(&out));
    assert_eq!(tree(&d), before);
}

#[test]
fn a_refusal_writes_nothing_and_the_diagnostic_says_why() {
    // the target exists
    let d = project("exists");
    put(&d, &[("usecase/misc/greet.nrv", "class Other {\n\n  fn f() -> integer { 1 }\n\n}\n")]);
    let before = tree(&d);
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(stderr(&out).contains("not moved: `usecase/misc/greet.nrv` already exists"), "{}", stderr(&out));
    assert_eq!(tree(&d), before);
    // a composition file
    let d = tmp("composition");
    put(&d, &[("composition/main.nrv", "usecase Main \"Runs\" {\n\n  fn run() -> integer { 1 }\n\n}\n")]);
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(stderr(&out).contains("not moved: a declaration in `composition/`"), "{}", stderr(&out));
    // another error in the project
    let d = project("other");
    put(&d, &[("misc/bad.nrv", "class Bad {\n\n  fn f() -> integer { \"x\" }\n\n}\n")]);
    let before = tree(&d);
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(stderr(&out).contains("not moved: the project has other errors"), "{}", stderr(&out));
    assert_eq!(tree(&d), before);
}

#[test]
fn a_move_that_would_break_the_project_is_not_made() {
    // after the move the usecase layer would import an outer layer (E0501)
    let d = tmp("breaks");
    put(&d, &[
        ("infra/store.nrv", "class Store {\n\n  fn get() -> integer { 1 }\n\n}\n"),
        ("infra/greet.nrv", "import infra.store\n\nusecase Greet \"Greets\" {\n\n  fn run() -> integer { Store.get() }\n\n}\n"),
        ("composition/main.nrv", "import infra.greet\n\nclass Main {\n\n  fn main() needs Console { print(to_text(Greet.run())) }\n\n}\n"),
    ]);
    let before = tree(&d);
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("not moved: the move breaks E0501"), "{}", stderr(&out));
    assert_eq!(tree(&d), before);
}

#[test]
fn read_only_moves_nothing_and_names_the_target() {
    let d = project("readonly");
    let before = tree(&d);
    let out = nerva(&["check", d.to_str().unwrap(), "--read-only"]);
    assert!(stderr(&out).contains("run `nerva check` to move it to `usecase/misc/greet.nrv`"), "{}", stderr(&out));
    assert_eq!(tree(&d), before);
}

#[test]
fn a_single_file_is_never_moved() {
    let d = tmp("single");
    put(&d, &[("greet.nrv", GREET)]);
    let f = d.join("greet.nrv");
    let out = nerva(&["check", f.to_str().unwrap()]);
    assert!(!out.status.success() && stderr(&out).contains("not moved: a single file"), "{}", stderr(&out));
    assert!(f.exists());
}

#[test]
fn dry_run_reports_exactly_the_edits_an_applied_run_makes() {
    let d = project("dry");
    let before = tree(&d);
    let out = nerva(&["check", d.to_str().unwrap(), "--dry-run", "--format=json"]);
    assert_eq!(tree(&d), before, "dry run writes nothing");
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let p = &report["result"]["placement"];
    assert_eq!(p["dry_run"], true);
    let moves: Vec<(&str, &str)> = p["moves"].as_array().unwrap().iter().map(|m| (m["from"].as_str().unwrap(), m["to"].as_str().unwrap())).collect();
    assert_eq!(moves, [("misc/greet.nrv", "usecase/misc/greet.nrv"), ("tests/misc/greet.nrvt", "tests/usecase/misc/greet.nrvt")]);
    // apply to a copy and compare each edit with the text that actually changed
    let applied = project("dry-applied");
    assert!(nerva(&["check", applied.to_str().unwrap()]).status.success());
    let after = texts(&applied);
    for e in p["edits"].as_array().unwrap() {
        let line = after[e["file"].as_str().unwrap()].lines().nth(e["line"].as_u64().unwrap() as usize - 1).unwrap().to_string();
        let col = e["col"].as_u64().unwrap() as usize - 1;
        assert!(line[col..].starts_with(e["after"].as_str().unwrap()), "{line}");
    }
    assert_eq!(p["edits"].as_array().unwrap().len(), 2);
}

#[test]
fn a_moved_project_runs_the_same_in_the_interpreter_and_a_binary() {
    let d = project("parity");
    assert!(nerva(&["check", d.to_str().unwrap()]).status.success());
    let run = nerva(&["run", d.to_str().unwrap()]);
    let bin = d.join("app-bin");
    let build = nerva(&["build", d.to_str().unwrap(), &format!("--out={}", bin.display())]);
    assert!(build.status.success(), "{}", stderr(&build));
    let built = Command::new(&bin).output().unwrap();
    assert_eq!(run.stdout, built.stdout);
    assert_eq!(String::from_utf8_lossy(&run.stdout), "2\n");
}

#[test]
fn a_misplaced_infra_moves_even_though_it_is_an_implementation() {
    let d = tmp("infra");
    let contract = "contract Store {\n  fn get() -> integer\n}\n";
    let infra = "import usecase.store\n\ninfra Db satisfies Store {\n\n  fn get() -> integer { 1 }\n\n}\n";
    let main = "import usecase.store\nimport misc.db\n\nclass Main {\n\n  fn main() needs Console, Store { print(to_text(Store.get())) }\n\n}\n\ncomposition App {\n  bind Store to Db\n  start Main.main\n}\n";
    put(&d, &[("usecase/store.nrv", contract), ("misc/db.nrv", infra), ("composition/main.nrv", main)]);
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("moved: misc/db.nrv -> infra/misc/db.nrv"), "{}", stderr(&out));
    let t = texts(&d);
    assert!(t["composition/main.nrv"].contains("import infra.misc.db\n") && t.contains_key("infra/misc/db.nrv") && !d.join("misc").exists());
    let before = tree(&d);
    assert!(nerva(&["check", d.to_str().unwrap()]).status.success());
    assert_eq!(before, tree(&d), "a second check writes nothing");
    assert_eq!(String::from_utf8_lossy(&nerva(&["run", d.to_str().unwrap()]).stdout), "1\n");
}

#[test]
fn a_misplaced_host_moves_with_its_importer_and_test() {
    let d = tmp("host");
    let host = "host Http \"Serves\" {\n\n  fn run() needs Console { print(\"up\") }\n\n}\n";
    let main = "import web.http\n\ncomposition App {\n  start Http\n}\n";
    let test = "import web.http\n\ntest for Http {\n  test \"runs\" {\n    bind Console to MemConsole\n    Http.run()\n    assert 1 == 1\n  }\n}\n";
    put(&d, &[("web/http.nrv", host), ("composition/main.nrv", main), ("tests/web/http.nrvt", test)]);
    let read = nerva(&["check", "--read-only", d.to_str().unwrap()]);
    assert!(stderr(&read).contains("E0510"), "{}", stderr(&read));
    assert!(d.join("web/http.nrv").exists(), "--read-only writes nothing");
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("moved: web/http.nrv -> host/web/http.nrv"), "{}", stderr(&out));
    let t = texts(&d);
    assert!(t["composition/main.nrv"].contains("import host.web.http\n") && t["tests/host/web/http.nrvt"].contains("import host.web.http\n") && !d.join("web").exists());
    let before = tree(&d);
    assert!(nerva(&["check", d.to_str().unwrap()]).status.success());
    assert_eq!(before, tree(&d), "a second check writes nothing");
    assert_eq!(String::from_utf8_lossy(&nerva(&["run", d.to_str().unwrap()]).stdout), "up\n");
}

mod common;
