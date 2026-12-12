//! E0505 for `Infra.op` inside a test (not E0101), E0615 for a second composition that starts or binds, and text-mode `check` output.
use std::process::Command;

fn nerva(args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap();
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn tmp(name: &str, files: &[(&str, &str)]) -> String {
    let d = std::env::temp_dir().join(format!("nerva-infra-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for (n, t) in files {
        let p = d.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    d.to_str().unwrap().to_string()
}

const CONTRACT: &str = "contract Repo {\n  fn amount() -> integer\n}\n";
const INFRA: &str = "infra FileRepo satisfies Repo {\n  fn amount() -> integer { 1 }\n}\n";
const MAIN: &str = "class Main {\n  fn main() needs Repo { Repo.amount() }\n}\n";

#[test]
fn direct_infra_call_in_a_test_is_e0505() {
    let p = tmp("e0505", &[
        ("usecase/repo.nrv", CONTRACT),
        ("infra/file_repo.nrv", &format!("import usecase.repo\n\n{INFRA}")),
        ("tests/infra/file_repo.nrvt", "import infra.file_repo\n\ntest for FileRepo {\n  test \"direct\" { assert FileRepo.amount() == 1 }\n}\n"),
    ]);
    let t = nerva(&["check", &p]);
    assert!(t.contains("E0505") && !t.contains("E0101"), "{t}");
}

#[test]
fn second_composition_is_e0615() {
    let comp = |n: &str| format!("composition {n} {{\n  bind Repo to FileRepo\n  start Main.main\n}}\n");
    let p = tmp("e0615", &[
        ("main.nrv", &format!("{CONTRACT}\n{INFRA}\n{MAIN}")),
        ("composition/a.nrv", &comp("A")),
        ("composition/b.nrv", &comp("B")),
    ]);
    let t = nerva(&["check", &p]);
    assert!(t.contains("E0615"), "{t}");
}
