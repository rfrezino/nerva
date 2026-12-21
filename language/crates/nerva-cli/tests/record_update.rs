//! Record update `Type(..base, field: value)` (RFC-047): a copy with some fields replaced. `nerva run` and a built binary agree;
//! unknown fields, wrong types, repeated fields and non-records are refused; `rename` follows an updated field and the type name.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"type Order { id: integer, total: integer, note: text, paid: bool }

class Orders {
  fn pay(o: Order) -> Order {
    Order(..o, paid: true, note: "paid")
  }

  fn bump(o: Order) -> Order {
    Order(..o, total: o.total + 1)
  }

  fn same(o: Order) -> Order {
    Order(..o)
  }

  fn flag(b: bool) -> text {
    if b { "yes" } else { "no" }
  }

  fn main() needs Console {
    let o = Order(1, 500, "new", false)
    print(to_text(Orders.pay(o).total) + " " + Orders.pay(o).note + " " + Orders.flag(o.paid) + " " + to_text(Orders.bump(Orders.bump(o)).total) + " " + Orders.flag(Orders.same(o) == o))
  }
}
"#;

const TESTS: &str = r#"import main

test for Orders {
  test "Pay changes only what it names" {
    let o = Order(1, 500, "new", false)
    assert Orders.pay(o) == Order(1, 500, "paid", true)
    assert o.paid == false
  }

  test "An update with no field is a copy" {
    assert Orders.same(Order(2, 1, "x", false)) == Order(2, 1, "x", false)
  }

  test "Updates chain" {
    assert Orders.bump(Orders.bump(Order(1, 1, "", false))).total == 3
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, main: &str, tests: Option<&str>) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-record-update-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), main).unwrap();
    if let Some(t) = tests {
        std::fs::write(dir.join("tests/main.nrvt"), t).unwrap();
    }
    dir
}

#[test]
fn run_test_and_build_agree() {
    let dir = project("ok", MAIN, Some(TESTS));
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "500 paid no 502 yes\n");
    let t = run(Command::new(BIN).arg("test").arg(&dir));
    assert!(t.contains("3 passed, 0 failed"), "{t}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}

fn check(tag: &str, body: &str) -> String {
    let dir = project(tag, &format!("type Order {{\n  id: integer,\n  total: integer,\n}}\n\ntype Other {{\n  id: integer,\n}}\n\nclass Lab {{\n\n{body}\n\n}}\n"), None);
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_bad_update_is_refused() {
    let unknown = check("field", "  fn f(o: Order) -> Order { Order(..o, size: 1) }");
    assert!(unknown.contains("E0101") && unknown.contains("no field `size`") && unknown.contains("id, total"), "{unknown}");
    let wrong = check("type", "  fn f(o: Order) -> Order { Order(..o, total: \"x\") }");
    assert!(wrong.contains("E0201"), "{wrong}");
    let twice = check("twice", "  fn f(o: Order) -> Order { Order(..o, total: 1, total: 2) }");
    assert!(twice.contains("E0202") && twice.contains("given twice"), "{twice}");
    let other = check("other", "  fn f(x: Other) -> Order { Order(..x) }");
    assert!(other.contains("E0201"), "{other}");
    let not_record = check("int", "  fn f(x: integer) -> integer { Nope(..x, a: 1) }");
    assert!(not_record.contains("E0101") && not_record.contains("unknown type"), "{not_record}");
    let ok = check("fine", "  fn f(o: Order) -> Order { Order(..o, total: 1) }");
    assert!(!ok.contains("\"E0"), "{ok}");
}

#[test]
fn rename_follows_an_updated_field_and_the_type() {
    let dir = project("rename", MAIN, None);
    run(Command::new(BIN).args(["rename", dir.to_str().unwrap(), "Order", "Invoice"]));
    let src = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    assert!(src.contains("Invoice(..o, paid: true") && !src.contains("Order("), "{src}");
    run(Command::new(BIN).args(["rename", dir.to_str().unwrap(), "Invoice.note", "memo"]));
    let src = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    assert!(src.contains("memo: \"paid\"") && src.contains("memo: text"), "{src}");
    let _ = std::fs::remove_dir_all(&dir);
}
