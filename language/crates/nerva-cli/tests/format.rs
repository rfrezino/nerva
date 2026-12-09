use std::path::PathBuf;
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

#[test]
fn format_makes_a_file_pass_check() {
    let dir = std::env::temp_dir().join(format!("nerva-fmt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.nrv");
    std::fs::write(&file, "class Calc{fn   add(a:integer,b:integer)->integer{a+b}}").unwrap();
    let path = file.to_str().unwrap();
    assert!(!nerva(&["check", "--read-only", path]).status.success(), "unformatted source must fail check");
    assert!(nerva(&["format", path]).status.success());
    assert!(nerva(&["check", path]).status.success(), "formatted source must pass check");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "class Calc {\n  fn add(a: integer, b: integer) -> integer { a + b }\n}\n");
}

const MESSY: &str = "class Calc{fn   add(a:integer,b:integer)->integer{a+b}}";
const CANON: &str = "class Calc {\n  fn add(a: integer, b: integer) -> integer { a + b }\n}\n";

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-autofmt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn json(args: &[&str]) -> serde_json::Value {
    serde_json::from_slice(&nerva(&[args, &["--format=json"]].concat()).stdout).unwrap()
}

#[test]
fn check_formats_by_default() {
    let d = tmp("default");
    let file = d.join("main.nrv");
    std::fs::write(&file, MESSY).unwrap();
    let p = d.to_str().unwrap();
    let first = json(&["check", p]);
    assert_eq!(first["result"]["formatted"], serde_json::json!(["main.nrv"]), "{first}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), CANON);
    let second = json(&["check", p]);
    assert!(second.get("result").is_none_or(|r| r.is_null()), "{second}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), CANON);
    let text = nerva(&["check", p]);
    assert!(text.status.success() && text.stderr.is_empty());
}

#[test]
fn check_prints_a_formatted_line_in_text_mode() {
    let d = tmp("text");
    std::fs::write(d.join("main.nrv"), MESSY).unwrap();
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("formatted: main.nrv"));
}

#[test]
fn check_read_only_keeps_e0901() {
    let d = tmp("ro");
    let file = d.join("main.nrv");
    std::fs::write(&file, MESSY).unwrap();
    let out = nerva(&["check", "--read-only", "--format=json", d.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("E0901"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), MESSY);
}

#[test]
fn check_skips_unparseable() {
    let d = tmp("bad");
    std::fs::write(d.join("a_bad.nrv"), "class {{{").unwrap();
    std::fs::write(d.join("b_ok.nrv"), MESSY).unwrap();
    let out = nerva(&["check", d.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(d.join("a_bad.nrv")).unwrap(), "class {{{");
    assert_eq!(std::fs::read_to_string(d.join("b_ok.nrv")).unwrap(), CANON);
}

#[test]
fn check_skips_packages() {
    let root = tmp("pkg");
    let d = root.join("app");
    std::fs::create_dir_all(root.join("pk")).unwrap();
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("nerva.toml"), "[packages]\npk = \"../pk\"\n").unwrap();
    std::fs::write(root.join("pk/x.nrv"), "class Pk{fn   one()->integer{1}}").unwrap();
    std::fs::write(d.join("main.nrv"), CANON).unwrap();
    nerva(&["check", d.to_str().unwrap()]);
    assert_eq!(std::fs::read_to_string(root.join("pk/x.nrv")).unwrap(), "class Pk{fn   one()->integer{1}}");
}

#[test]
fn check_dump_ast_with_format() {
    let d = tmp("dump");
    std::fs::write(d.join("main.nrv"), MESSY).unwrap();
    let v = json(&["check", "--dump=ast", d.to_str().unwrap()]);
    assert!(v["result"]["ast_version"].is_number() && v["result"]["files"].is_array(), "{v}");
    assert_eq!(v["result"]["formatted"], serde_json::json!(["main.nrv"]));
}

#[test]
fn built_binary_matches_after_autoformat() {
    let d = tmp("parity");
    std::fs::write(d.join("main.nrv"), "class Main{fn   main()->integer{7}}").unwrap();
    let p = d.to_str().unwrap();
    assert!(nerva(&["check", p]).status.success());
    let bin = d.join("prog");
    assert!(nerva(&["build", p, &format!("--out={}", bin.display())]).status.success());
    let ran = nerva(&["run", p]);
    let built = Command::new(&bin).output().unwrap();
    assert_eq!(ran.stdout, built.stdout);
    assert_eq!(ran.status.code(), built.status.code());
}
