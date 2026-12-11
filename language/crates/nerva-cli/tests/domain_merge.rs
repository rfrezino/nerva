//! RFC-038 phases 4 and 5: the `composition` keyword (old `application` is W0712) and `domain/` merged into `usecase/`.
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

fn tmp(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-domain-merge-{name}-{}", std::process::id()));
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

const TYPES: &str = "type Cents = integer\n\ncontract Store {\n  fn stored() -> integer\n}\n";
const MAIN: &str = "import domain.money\n\nclass Main {\n  fn main() needs Console { print(\"ok\") }\n\n  fn show(c: Cents) -> integer { 1 }\n}\n";
const OLD_ROOT: &str = "class Quiet satisfies Logger {\n  fn log(t: text) -> unit { () }\n}\n\ncontract Logger {\n  fn log(t: text) -> unit\n}\n\nclass Main {\n  fn main() needs Logger { Logger.log(\"hi\") }\n}\n\napplication App {\n  bind Logger to Quiet\n  start Main.main\n}\n";

#[test]
fn the_old_spelling_is_w0712_read_only_and_check_rewrites_it_once() {
    let d = tmp("old", &[("main.nrv", OLD_ROOT)]);
    let p = d.to_str().unwrap();
    let ro = out(&nerva(&["check", "--read-only", p]));
    assert!(ro.contains("W0712") && ro.contains("E0901"), "{ro}");
    assert!(read(&d, "main.nrv").contains("application App"), "read-only writes nothing");
    assert!(nerva(&["check", p]).status.success());
    let text = read(&d, "main.nrv");
    assert!(text.contains("composition App {") && !text.contains("application App"), "{text}");
    assert!(!out(&nerva(&["check", "--read-only", p])).contains("W0712"));
    let before = std::fs::metadata(d.join("main.nrv")).unwrap().modified().unwrap();
    assert!(nerva(&["check", p]).status.success());
    assert_eq!(before, std::fs::metadata(d.join("main.nrv")).unwrap().modified().unwrap(), "a second check writes nothing");
}

#[test]
fn run_and_build_accept_the_old_spelling_and_the_new_one() {
    for (name, src) in [("run-old", OLD_ROOT.to_string()), ("run-new", OLD_ROOT.replace("application App", "composition App"))] {
        let d = tmp(name, &[("main.nrv", &src)]);
        let p = d.to_str().unwrap();
        let run = nerva(&["run", p]);
        assert!(run.status.success(), "{}", out(&run));
        let bin = d.join("app.bin");
        let build = nerva(&["build", p, &format!("--out={}", bin.display())]);
        assert!(build.status.success(), "{}", out(&build));
        assert_eq!(Command::new(&bin).output().unwrap().stdout, run.stdout, "{name}: binary and interpreter agree");
    }
}

#[test]
fn composition_errors_use_the_new_word() {
    let d = tmp("e0605", &[("usecase/app.nrv", "composition A {\n}\n")]);
    assert!(out(&nerva(&["check", "--read-only", d.to_str().unwrap()])).contains("`composition` belongs in the composition root"));
}

#[test]
fn a_types_only_domain_file_moves_to_usecase_with_its_importers() {
    for folder in ["domain", "application"] {
        let d = tmp(folder, &[(&format!("{folder}/money.nrv"), TYPES), ("composition/main.nrv", &MAIN.replace("domain", folder)), (&format!("tests/{folder}/money.nrv"), "")]);
        let _ = std::fs::remove_file(d.join(format!("tests/{folder}/money.nrv")));
        let p = d.to_str().unwrap();
        let ro = out(&nerva(&["check", "--read-only", p]));
        assert!(ro.contains("W0713"), "{ro}");
        assert!(d.join(format!("{folder}/money.nrv")).exists(), "read-only moves nothing");
        nerva(&["check", "--dry-run", p]);
        assert!(d.join(format!("{folder}/money.nrv")).exists(), "dry-run moves nothing");
        let run = nerva(&["check", p]);
        assert!(run.status.success(), "{}", out(&run));
        assert_eq!(read(&d, "usecase/money.nrv"), TYPES);
        assert!(!d.join(format!("{folder}/money.nrv")).exists());
        assert!(read(&d, "composition/main.nrv").starts_with("import usecase.money"));
        assert!(!out(&nerva(&["check", p])).contains("moved:"), "a second run moves nothing");
    }
}

#[test]
fn a_file_with_a_plain_class_stays() {
    for folder in ["domain", "application"] {
        let src = format!("{TYPES}\nclass Money {{\n  fn zero() -> integer {{ 0 }}\n}}\n");
        let d = tmp(&format!("class-{folder}"), &[(&format!("{folder}/money.nrv"), &src), ("composition/main.nrv", &MAIN.replace("domain", folder))]);
        let run = nerva(&["check", d.to_str().unwrap()]);
        assert!(run.status.success(), "{}", out(&run));
        assert!(d.join(format!("{folder}/money.nrv")).exists() && !d.join("usecase").exists());
    }
}

#[test]
fn an_existing_target_is_refused() {
    let d = tmp("clash", &[("domain/money.nrv", TYPES), ("usecase/money.nrv", "type Other = integer\n"), ("composition/main.nrv", MAIN)]);
    let o = out(&nerva(&["check", d.to_str().unwrap()]));
    assert!(o.contains("not moved") && o.contains("already exists"), "{o}");
    assert!(d.join("domain/money.nrv").exists());
}

#[test]
fn usecase_may_import_domain_but_not_infrastructure_and_contracts_belong_in_usecase() {
    let class = "class Use {\n  fn f() -> integer { 1 }\n}\n";
    let d = tmp("rank-ok", &[("domain/d.nrv", "class D {\n  fn f() -> integer { 1 }\n}\n"), ("usecase/u.nrv", &format!("import domain.d\n\n{class}"))]);
    assert!(!out(&nerva(&["check", "--read-only", d.to_str().unwrap()])).contains("E0501"));
    let d = tmp("rank-bad", &[("infrastructure/i.nrv", "class I {\n  fn f() -> integer { 1 }\n}\n"), ("usecase/u.nrv", &format!("import infrastructure.i\n\n{class}"))]);
    assert!(out(&nerva(&["check", "--read-only", d.to_str().unwrap()])).contains("E0501"));
    let d = tmp("e0502", &[("delivery/c.nrv", "contract C {\n  fn f() -> unit\n}\n")]);
    assert!(out(&nerva(&["check", "--read-only", d.to_str().unwrap()])).contains("contracts belong in usecase, not delivery"));
}

#[test]
fn nerva_new_creates_the_new_folders() {
    let d = std::env::temp_dir().join(format!("nerva-new-folders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    assert!(nerva(&["new", d.to_str().unwrap()]).status.success());
    for f in ["usecase", "infra", "delivery", "composition", "tests"] {
        assert!(d.join(f).is_dir(), "{f}");
    }
    assert!(!d.join("domain").exists() && !d.join("application").exists());
}
