//! `Record.field` as a function name: the key function of `sort_by`, `group_by`, `find_by` and the other function-name built-ins.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.list
import std.map
import std.option

type Item { name: text, qty: integer, price: decimal }

class Lab {
  fn names(xs: List<Item>) -> text {
    fold(map(xs, Item.name), "", Lab.join)
  }

  fn join(acc: text, s: text) -> text { acc + s + " " }

  fn main() needs Console {
    let xs = [Item("pear", 3, 1.50), Item("apple", 5, 0.75), Item("fig", 3, 2.00)]
    print(Lab.names(ListOps.sort_by(xs, Item.name)))
    print(Lab.names(ListOps.sort_by_desc(xs, Item.price)))
    print(Lab.names(ListOps.sort_by(xs, Item.qty)))
    print(to_text(MapOps.count(ListOps.group_by(xs, Item.qty))))
    print(to_text(OptionOps.unwrap_or(MapOps.get(ListOps.count_by(xs, Item.qty), 3), 0)))
    print(Lab.names(ListOps.filter_by(xs, Item.qty, 3)))
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, main: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-field-keys-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), main).unwrap();
    dir
}

#[test]
fn run_and_build_agree() {
    let dir = project("run", MAIN);
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "apple fig pear \nfig pear apple \npear fig apple \n2\n2\npear fig \n", "{out}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bad_field_is_refused() {
    let body = "import std.list\ntype Item { name: text, tags: List<text> }\nclass Lab {\n  fn f(xs: List<Item>) -> List<Item> { ListOps.sort_by(xs, Item.nope) }\n  fn g(xs: List<Item>) -> List<Item> { ListOps.sort_by(xs, Item.tags) }\n}\n";
    let dir = project("bad", body);
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("unknown function `Item.nope`"), "{s}");
    assert!(s.contains("E0201"), "a list is not a sort key: {s}");
    let _ = std::fs::remove_dir_all(&dir);
}
