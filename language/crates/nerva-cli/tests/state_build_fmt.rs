//! `State` keeps text in memory, empty per test; `build` formats own files first (RFC-030).
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

#[test]
fn state_roundtrips_and_starts_empty_in_each_test() {
    let dir = std::env::temp_dir().join(format!("nerva-state-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn bump() -> text needs State {\n    state_set(\"k\", state_get(\"k\", \"a\") + \"b\")\n    state_get(\"k\", \"\")\n  }\n}\n").unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), "import main\n\ntest for Main {\n  test \"first\" {\n    bind State to MemState()\n    assert Main.bump() == \"ab\"\n    assert Main.bump() == \"abb\"\n  }\n\n  test \"second starts empty\" {\n    bind State to MemState()\n    assert Main.bump() == \"ab\"\n  }\n}\n").unwrap();
    let out = nerva(&["test", dir.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.ends_with("2 passed, 0 failed\n"), "{text} {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn build_formats_unless_read_only() {
    let dir = std::env::temp_dir().join(format!("nerva-buildfmt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let messy = "class Main {\nfn main() needs Console { print(\"hi\") }\n}\n";
    let (src, bin) = (dir.join("main.nrv"), dir.join("app"));
    std::fs::write(&src, messy).unwrap();
    let out = nerva(&["build", dir.to_str().unwrap(), "--read-only", &format!("--out={}", bin.display())]);
    assert_eq!(std::fs::read_to_string(&src).unwrap(), messy, "--read-only must not write: {}", String::from_utf8_lossy(&out.stderr));
    let out = nerva(&["build", dir.to_str().unwrap(), &format!("--out={}", bin.display())]);
    let formatted = std::fs::read_to_string(&src).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_ne!(formatted, messy, "build must format: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn state_delete_and_sorted_keys_match_between_run_and_build() {
    let dir = std::env::temp_dir().join(format!("nerva-state-keys-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("main.nrv"),
        "class Main {\n  fn main() needs State, Console {\n    state_set(\"b\", \"1\")\n    state_set(\"a\", \"2\")\n    state_set(\"c\", \"3\")\n    state_delete(\"b\")\n    state_delete(\"zz\")\n    print(join_text(state_keys(), \",\") + \" \" + state_get(\"b\", \"gone\"))\n  }\n}\n",
    )
    .unwrap();
    let ran = nerva(&["run", dir.to_str().unwrap()]);
    let bin = dir.join("app");
    assert!(nerva(&["build", dir.to_str().unwrap(), &format!("--out={}", bin.display())]).status.success());
    let built = Command::new(&bin).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "a,c gone\n", "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(ran.stdout, built.stdout);
}
