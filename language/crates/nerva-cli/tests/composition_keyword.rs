//! RFC-038: the `composition` keyword (`application` is a parse error) and the layer folders (`usecase/`, `infra/`, `host/`; old names are E0614).
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-composition-kw-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for (n, t) in files {
        let p = d.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    d
}

fn read(d: &Path, f: &str) -> String {
    std::fs::read_to_string(d.join(f)).unwrap_or_default()
}

fn out(o: &std::process::Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

const OLD_ROOT: &str = "class Quiet satisfies Logger {\n  fn log(t: text) -> unit { () }\n}\n\ncontract Logger {\n  fn log(t: text) -> unit\n}\n\nclass Main {\n  fn main() needs Logger { Logger.log(\"hi\") }\n}\n\napplication App {\n  bind Logger to Quiet\n  start Main.main\n}\n";

#[test]
fn application_keyword_is_a_parse_error() {
    let d = tmp("old", &[("main.nrv", OLD_ROOT)]);
    let p = d.to_str().unwrap();
    let o = nerva(&["check", p]);
    assert_eq!(o.status.code(), Some(1));
    let t = out(&o);
    assert!(t.contains("E0001") && t.contains("`composition`") && t.contains("found `application`"), "{t}");
    assert!(read(&d, "main.nrv").contains("application App"), "nothing is rewritten");
}

#[test]
fn run_and_build_agree_on_a_composition() {
    let main = OLD_ROOT.replace("application App", "composition App").replace("contract Logger {\n  fn log(t: text) -> unit\n}\n\n", "");
    let d = tmp("run-new", &[("contracts.nrv", "contract Logger {\n  fn log(t: text) -> unit\n}\n"), ("main.nrv", &format!("import contracts\n\n{main}"))]);
    let p = d.to_str().unwrap();
    let run = nerva(&["run", p]);
    assert!(run.status.success(), "{}", out(&run));
    let bin = d.join("app.bin");
    let build = nerva(&["build", p, &format!("--out={}", bin.display())]);
    assert!(build.status.success(), "{}", out(&build));
    assert_eq!(Command::new(&bin).output().unwrap().stdout, run.stdout, "binary and interpreter agree");
}

#[test]
fn composition_errors_use_the_new_word() {
    let d = tmp("e0605", &[("usecase/app.nrv", "composition A {\n}\n")]);
    assert!(out(&nerva(&["check", "--read-only", d.to_str().unwrap()])).contains("`composition` belongs in the composition root"));
}

#[test]
fn an_old_layer_folder_is_e0614_and_check_moves_nothing() {
    let d = tmp("e0614", &[("application/greet.nrv", "usecase Greet \"Greets\" {\n  fn run() -> integer { 1 }\n}\n")]);
    let o = nerva(&["check", d.to_str().unwrap()]);
    let t = out(&o);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("E0614") && t.contains("`usecase/greet.nrv`") && !t.contains("E0510"), "{t}");
    assert!(d.join("application/greet.nrv").exists() && !d.join("usecase").exists(), "nothing moves");
}

#[test]
fn layer_rules_name_the_new_folders() {
    let class = "class Use {\n  fn f() -> integer { 1 }\n}\n";
    let d = tmp("rank-bad", &[("infra/i.nrv", "class I {\n  fn f() -> integer { 1 }\n}\n"), ("usecase/u.nrv", &format!("import infra.i\n\n{class}"))]);
    assert!(out(&nerva(&["check", "--read-only", d.to_str().unwrap()])).contains("E0501"));
    let d = tmp("e0502", &[("host/c.nrv", "contract C {\n  fn f() -> unit\n}\n")]);
    assert!(out(&nerva(&["check", "--read-only", d.to_str().unwrap()])).contains("contracts belong in usecase, not host"));
}

#[test]
fn nerva_new_creates_the_new_folders() {
    let d = std::env::temp_dir().join(format!("nerva-new-folders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    assert!(nerva(&["new", d.to_str().unwrap()]).status.success());
    for f in ["usecase", "infra", "host", "composition", "tests"] {
        assert!(d.join(f).is_dir(), "{f}");
    }
    assert!(!d.join("domain").exists() && !d.join("application").exists() && !d.join("delivery").exists());
}
