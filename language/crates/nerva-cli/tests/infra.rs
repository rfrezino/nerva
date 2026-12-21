//! RFC-038 phase 3: an `infra` runs the same in the interpreter and in a built binary, `usecase` and
//! `host` stay identifiers, and the AST dump names the keyword.
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-infra-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// `nerva run` and a built binary must print the same and exit the same.
fn same_in_both_modes(dir: &Path) -> String {
    let d = dir.to_str().unwrap();
    let run = nerva(&["run", d]);
    let out = dir.join("app-bin");
    let build = nerva(&["build", d, &format!("--out={}", out.display())]);
    assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
    let built = Command::new(&out).output().unwrap();
    assert_eq!(run.stdout, built.stdout, "stdout differs in {d}: {}", String::from_utf8_lossy(&built.stderr));
    assert_eq!(run.status.code(), built.status.code(), "exit differs in {d}");
    String::from_utf8_lossy(&run.stdout).into_owned()
}

#[test]
fn an_infra_runs_the_same_in_the_interpreter_and_a_binary() {
    let d = tmp("run");
    std::fs::create_dir_all(d.join("domain")).unwrap();
    std::fs::create_dir_all(d.join("infra")).unwrap();
    std::fs::write(d.join("domain/store.nrv"), "contract Store {\n  fn get(n: integer) -> integer\n}\n").unwrap();
    std::fs::write(d.join("infra/db.nrv"), "import domain.store\n\ninfra Db satisfies Store {\n\n  fn get(n: integer) -> integer { self.twice(n) + 1 }\n\n  private fn twice(n: integer) -> integer { n * 2 }\n\n}\n").unwrap();
    std::fs::write(d.join("main.nrv"), "import domain.store\nimport infra.db\n\nclass Main {\n\n  fn main() needs Console, Store { print(to_text(Store.get(20))) }\n\n}\n\ncomposition App {\n  bind Store to Db\n  start Main.main\n}\n").unwrap();
    assert_eq!(same_in_both_modes(&d), "41\n");
}

#[test]
fn every_valid_conformance_infra_runs_the_same_in_both_modes() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/architecture");
    let mut n = 0;
    for e in std::fs::read_dir(cases).unwrap() {
        let e = e.unwrap();
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("infra_valid") || !e.path().join("input/main.nrv").exists() {
            continue;
        }
        let d = tmp(&name);
        copy(&e.path().join("input"), &d);
        assert!(!same_in_both_modes(&d).is_empty(), "{name} prints nothing");
        n += 1;
    }
    assert!(n >= 4, "found {n} runnable infra cases");
}

#[test]
fn infra_is_still_an_identifier() {
    let d = tmp("ident");
    std::fs::write(d.join("main.nrv"), "class Main {\n\n  fn infra(infra: text) -> text { infra }\n\n  fn main() needs Console { print(self.infra(\"ok\")) }\n\n}\n").unwrap();
    let out = nerva(&["check", "--read-only", d.to_str().unwrap()]);
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert_eq!(same_in_both_modes(&d), "ok\n");
}

#[test]
fn the_ast_dump_names_an_infra_and_its_version() {
    let d = tmp("ast");
    std::fs::create_dir_all(d.join("infra")).unwrap();
    std::fs::create_dir_all(d.join("domain")).unwrap();
    std::fs::write(d.join("domain/c.nrv"), "contract C {\n  fn f() -> unit\n}\n").unwrap();
    std::fs::write(d.join("infra/a.nrv"), "import domain.c\n\ninfra A \"d\" satisfies C {\n\n  fn f() -> unit {}\n\n}\n").unwrap();
    let dump = String::from_utf8_lossy(&nerva(&["check", "--dump=ast", "--read-only", d.to_str().unwrap()]).stdout).into_owned();
    assert!(dump.contains("\"kind\": \"infra\"") && dump.contains("\"description\": \"d\"") && dump.contains("\"ast_version\": 24"), "{dump}");
}

#[test]
fn renaming_an_infra_with_a_helper_edits_every_site() {
    let d = tmp("rename");
    std::fs::create_dir_all(d.join("domain")).unwrap();
    std::fs::create_dir_all(d.join("infra")).unwrap();
    std::fs::write(d.join("domain/store.nrv"), "contract Store {\n  fn get() -> integer\n}\n").unwrap();
    std::fs::write(d.join("infra/db.nrv"), "import domain.store\n\ninfra Db satisfies Store {\n\n  fn get() -> integer { self.one() }\n\n  private fn one() -> integer { 1 }\n\n}\n").unwrap();
    std::fs::write(d.join("main.nrv"), "import domain.store\nimport infra.db\n\nclass Main {\n\n  fn main() needs Console, Store { print(to_text(Store.get())) }\n\n}\n\ncomposition App {\n  bind Store to Db\n  start Main.main\n}\n").unwrap();
    let out = nerva(&["rename", d.to_str().unwrap(), "Db", "Sql"]);
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let t = std::fs::read_to_string(d.join("infra/db.nrv")).unwrap() + &std::fs::read_to_string(d.join("main.nrv")).unwrap();
    assert!(!t.contains("Db") && t.contains("infra Sql") && t.contains("self.one()") && t.contains("bind Store to Sql"), "{t}");
    assert_eq!(same_in_both_modes(&d), "1\n");
}

mod common;
