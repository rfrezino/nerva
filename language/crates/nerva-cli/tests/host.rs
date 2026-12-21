//! RFC-038 phase 6: a `host` runs the same in the interpreter and in a built binary, `host` and
//! `usecase` stay identifiers, and the AST dump names the keyword.
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-host-{name}"));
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
fn a_host_runs_the_same_in_the_interpreter_and_a_binary() {
    let d = tmp("run");
    std::fs::create_dir_all(d.join("usecase")).unwrap();
    std::fs::create_dir_all(d.join("host")).unwrap();
    std::fs::create_dir_all(d.join("composition")).unwrap();
    std::fs::write(d.join("usecase/greet.nrv"), "usecase Greet \"Adds one\" {\n\n  fn run(n: integer) -> integer { n + 1 }\n\n}\n").unwrap();
    std::fs::write(d.join("host/http.nrv"), "import usecase.greet\n\nhost Http \"Serves\" {\n\n  fn run() needs Console { print(to_text(Greet.run(41))) }\n\n}\n").unwrap();
    std::fs::write(d.join("composition/app.nrv"), "import host.http\n\ncomposition App {\n  start Http\n}\n").unwrap();
    assert_eq!(same_in_both_modes(&d), "42\n");
}

#[test]
fn start_class_fn_still_runs_in_both_modes() {
    let d = tmp("classfn");
    std::fs::write(d.join("main.nrv"), "class Main {\n\n  fn main() needs Console { print(\"ok\") }\n\n}\n\ncomposition App {\n  start Main.main\n}\n").unwrap();
    assert_eq!(same_in_both_modes(&d), "ok\n");
}

#[test]
fn every_valid_conformance_host_runs_the_same_in_both_modes() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/architecture");
    let mut n = 0;
    for e in std::fs::read_dir(cases).unwrap() {
        let e = e.unwrap();
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("host_valid") {
            continue;
        }
        let d = tmp(&name);
        copy(&e.path().join("input"), &d);
        assert_eq!(same_in_both_modes(&d), "2\n", "{name}");
        n += 1;
    }
    assert!(n >= 3, "found {n} runnable host cases");
}

#[test]
fn host_is_still_an_identifier() {
    let d = tmp("ident");
    std::fs::write(d.join("main.nrv"), "class Main {\n\n  fn host(host: text) -> text { host }\n\n  fn main() needs Console { print(self.host(\"ok\")) }\n\n}\n").unwrap();
    let out = nerva(&["check", "--read-only", d.to_str().unwrap()]);
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert_eq!(same_in_both_modes(&d), "ok\n");
}

#[test]
fn the_ast_dump_names_a_host_and_its_version() {
    let d = tmp("ast");
    std::fs::create_dir_all(d.join("host")).unwrap();
    std::fs::write(d.join("host/a.nrv"), "host A \"d\" {\n\n  fn run() -> unit {}\n\n}\n").unwrap();
    let dump = String::from_utf8_lossy(&nerva(&["check", "--dump=ast", "--read-only", d.to_str().unwrap()]).stdout).into_owned();
    assert!(dump.contains("\"kind\": \"host\"") && dump.contains("\"description\": \"d\"") && dump.contains("\"ast_version\": 24"), "{dump}");
}

#[test]
fn renaming_a_host_edits_the_start_site() {
    let d = tmp("rename");
    std::fs::create_dir_all(d.join("host")).unwrap();
    std::fs::create_dir_all(d.join("composition")).unwrap();
    std::fs::write(d.join("host/http.nrv"), "host Http \"Serves\" {\n\n  fn run() needs Console { print(\"up\") }\n\n}\n").unwrap();
    std::fs::write(d.join("composition/app.nrv"), "import host.http\n\ncomposition App {\n  start Http\n}\n").unwrap();
    let out = nerva(&["rename", d.to_str().unwrap(), "Http", "Web"]);
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let t = std::fs::read_to_string(d.join("host/http.nrv")).unwrap() + &std::fs::read_to_string(d.join("composition/app.nrv")).unwrap();
    assert!(!t.contains("Http") && t.contains("host Web") && t.contains("start Web"), "{t}");
    assert_eq!(same_in_both_modes(&d), "up\n");
}

/// A name that is also a capability cannot name a class that satisfies a contract; the message says so instead of "already defined".
#[test]
fn a_capability_name_on_an_implementation_is_explained() {
    let d = tmp("capname");
    std::fs::write(d.join("main.nrv"), "contract Greeter {\n  fn greet() -> text\n}\n\nclass Http satisfies Greeter {\n\n  fn greet() -> text { \"hi\" }\n\n}\n").unwrap();
    let out = nerva(&["check", d.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("E0103") && text.contains("capability name") && text.contains("rename it, for example `HttpItem`"), "{text}");
    assert!(!text.contains("already defined"), "{text}");
}

mod common;
