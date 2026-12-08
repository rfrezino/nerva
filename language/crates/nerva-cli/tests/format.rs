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
    assert!(!nerva(&["check", path]).status.success(), "unformatted source must fail check");
    assert!(nerva(&["format", path]).status.success());
    assert!(nerva(&["check", path]).status.success(), "formatted source must pass check");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "class Calc {\n  fn add(a: integer, b: integer) -> integer { a + b }\n}\n");
}
