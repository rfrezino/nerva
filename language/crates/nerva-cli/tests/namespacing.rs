//! Package files are namespaced by package: two packages may both ship `domain/x.nrv`.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn nerva(args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(path).output().unwrap()
}

/// A project whose packages `pa` and `pb` each have `domain/x.nrv` (distinct classes) and, in `pa`,
/// `application/use_x.nrv` that imports its own `domain.x`. `app_imports` and `body` are the app's.
fn project(name: &str, packages: &[&str], app_imports: &str, body: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("nerva-ns-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("app");
    let list: Vec<String> = packages.iter().map(|p| format!("{p} = \"../{p}\"")).collect();
    write(&dir, "nerva.toml", &format!("[packages]\n{}\n", list.join("\n")));
    write(&base, "pa/domain/x.nrv", "class Xa {\n  fn name() -> text { \"a\" }\n}\n");
    write(&base, "pa/application/use_x.nrv", "import domain.x\n\nclass UseX {\n  fn twice() -> text { Xa.name() + Xa.name() }\n}\n");
    write(&base, "pb/domain/x.nrv", "class Xb {\n  fn name() -> text { \"b\" }\n}\n");
    write(&dir, "composition/app.nrv", &format!("{app_imports}\n\nclass App {{\n  fn main() needs Console {{ {body} }}\n}}\n\napplication Demo {{\n  start App.main\n}}\n"));
    dir
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn both(o: &Output) -> String {
    format!("{}{}", stdout(o), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn two_packages_with_the_same_file_path_work_when_imported_qualified() {
    let dir = project("both", &["pa", "pb"], "import application.pa.use_x\nimport domain.pa.x\nimport domain.pb.x", "print(Xa.name() + Xb.name() + UseX.twice())");
    let check = nerva(&["check"], &dir);
    assert!(check.status.success(), "{}", both(&check));
    let run = nerva(&["run"], &dir);
    assert!(run.status.success(), "{}", both(&run));
    assert_eq!(stdout(&run).trim(), "abaa");
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}

#[test]
fn an_unqualified_import_that_two_packages_provide_is_ambiguous() {
    let dir = project("ambiguous", &["pa", "pb"], "import domain.x", "print(Xa.name())");
    let out = nerva(&["check"], &dir);
    let text = both(&out);
    assert!(!out.status.success() && text.contains("E0005") && text.contains("`domain.pa.x`") && text.contains("`domain.pb.x`"), "{text}");
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}

#[test]
fn the_old_unqualified_import_still_works_with_one_package() {
    let dir = project("single", &["pa"], "import domain.x\nimport application.use_x", "print(Xa.name() + UseX.twice())");
    let run = nerva(&["run"], &dir);
    assert!(run.status.success(), "{}", both(&run));
    assert_eq!(stdout(&run).trim(), "aaa");
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}

#[test]
fn a_built_binary_runs_from_another_directory() {
    let dir = project("build", &["pa", "pb"], "import domain.pa.x\nimport domain.pb.x", "print(Xa.name() + Xb.name())");
    let out = dir.join("app-bin");
    let build = nerva(&["build", &format!("--out={}", out.display())], &dir);
    assert!(build.status.success(), "{}", both(&build));
    let elsewhere = std::env::temp_dir();
    let run = Command::new(&out).current_dir(elsewhere).output().unwrap();
    assert_eq!(stdout(&run).trim(), "ab", "{}", both(&run));
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}
