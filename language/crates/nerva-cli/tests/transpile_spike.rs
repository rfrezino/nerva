//! The Rust backend spike (RFC-014): each program of the subset is built with `--transpile` and prints what `nerva run` prints.
//! Needs a real cargo (the one running these tests) and the repository's `nerva-runtime`; the first build compiles its
//! dependencies, later ones reuse the shared target directory.
use std::path::Path;
use std::process::Command;

fn check(src: &str, name: &str) {
    let dir = std::env::temp_dir().join(format!("nerva-spike-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let nerva = env!("CARGO_BIN_EXE_nerva");
    let run = Command::new(nerva).arg("run").arg(&dir).output().unwrap();
    assert!(run.status.success(), "run: {}", String::from_utf8_lossy(&run.stderr));
    let exe = dir.join("native");
    let b = Command::new(nerva).arg("build").arg(&dir).arg("--transpile").arg(format!("--out={}", exe.display())).output().unwrap();
    assert!(b.status.success(), "build: {}", String::from_utf8_lossy(&b.stderr));
    assert!(Path::new(&exe).exists());
    let native = Command::new(&exe).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&native.stdout), String::from_utf8_lossy(&run.stdout), "{name}: native output differs from nerva run");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recursion_and_arithmetic() {
    check("class Main {\n  fn fib(n: integer) -> integer { if n < 2 { n } else { self.fib(n - 1) + self.fib(n - 2) } }\n\n  fn main() needs Console { print(to_text(self.fib(20))) }\n}\n", "fib");
}

#[test]
fn lists_text_and_records() {
    for p in ["lists", "text", "records"] {
        let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../benchmark/perf/{p}/main.nrv"))).unwrap();
        check(&src, p);
    }
}

#[test]
fn var_for_break_and_continue() {
    check(
        "class Main {\n  fn main() needs Console {\n    var total = 0\n    for n in range(10) {\n      if n == 3 { continue }\n      if n == 8 { break }\n      total = total + n\n    }\n    print(to_text(total))\n  }\n}\n",
        "loops",
    );
}

#[test]
fn it_builds_from_outside_the_repository_with_the_embedded_runtime() {
    let dir = std::env::temp_dir().join(format!("nerva-spike-outside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn main() needs Console { print(\"native\") }\n}\n").unwrap();
    let exe = dir.join("native");
    // cwd is a temp directory and NERVA_RUNTIME_PATH is not set: the runtime comes from the toolchain binary itself
    let b = Command::new(env!("CARGO_BIN_EXE_nerva")).current_dir(&dir).env_remove("NERVA_RUNTIME_PATH").arg("build").arg(".").arg("--transpile").arg(format!("--out={}", exe.display())).output().unwrap();
    assert!(b.status.success(), "build: {}", String::from_utf8_lossy(&b.stderr));
    assert_eq!(String::from_utf8_lossy(&Command::new(&exe).output().unwrap().stdout), "native\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rustc_error_in_generated_code_names_the_nerva_line() {
    // a runtime without `core::print`: the generated Rust cannot compile, and the error must point at the `print` in the Nerva source
    let root = std::env::temp_dir().join(format!("nerva-spike-broken-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let rt = root.join("runtime");
    std::fs::create_dir_all(rt.join("src")).unwrap();
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nerva-runtime");
    std::fs::copy(real.join("Cargo.toml"), rt.join("Cargo.toml")).unwrap();
    for e in std::fs::read_dir(real.join("src")).unwrap().flatten() {
        std::fs::copy(e.path(), rt.join("src").join(e.file_name())).unwrap();
    }
    let core = std::fs::read_to_string(rt.join("src/core.rs")).unwrap().replace("pub fn print(", "pub fn print_removed(");
    std::fs::write(rt.join("src/core.rs"), core).unwrap();
    std::fs::write(root.join("main.nrv"), "class Main {\n  fn main() needs Console {\n    print(\"x\")\n  }\n}\n").unwrap();
    let b = Command::new(env!("CARGO_BIN_EXE_nerva")).env("NERVA_RUNTIME_PATH", &rt).arg("build").arg(&root).arg("--transpile").arg(format!("--out={}", root.join("native").display())).output().unwrap();
    let err = String::from_utf8_lossy(&b.stderr);
    assert_eq!(b.status.code(), Some(1), "{err}");
    assert!(err.contains("generated for main.nrv:") && err.contains("not in your program"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}
