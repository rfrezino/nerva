//! `add-param`, `remove-param`, `add-field`, `remove-field` and `remove` (RFC-060).
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const TYPES: &str = "type Order {\n  id: integer,\n}\n";
const MONEY: &str = "type Cents = integer\n";
const STORE: &str = "import domain.types\n\ncontract Store {\n  fn save(o: Order) -> integer\n}\n";
const MEM: &str = "import domain.store\nimport domain.types\n\ninfra Mem satisfies Store {\n\n  fn save(o: Order) -> integer {\n    o.id\n  }\n\n}\n";
const APP: &str = "import domain.store\nimport domain.types\n\nclass Shop {\n\n  fn double(n: integer) -> integer {\n    n + n\n  }\n\n  fn buy(id: integer) -> integer needs Store {\n    Store.save(\n      // the order\n      Order(id)\n    )\n  }\n\n  fn all(ids: List<integer>) -> List<integer> {\n    map(ids, Shop.double)\n  }\n\n}\n";
const TESTS: &str = "import domain.shop\nimport domain.store\nimport infra.mem\n\ntest for Shop {\n\n  test \"buys\" {\n    bind Store to Mem\n    assert Shop.buy(3) == 3\n    assert Shop.all([1]) == [2]\n  }\n\n}\n";

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-change-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (p, text) in [("domain/types.nrv", TYPES), ("domain/money.nrv", MONEY), ("domain/store.nrv", STORE), ("infra/mem.nrv", MEM), ("domain/shop.nrv", APP), ("tests/domain/shop.nrvt", TESTS)] {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    dir
}

fn nerva(args: &[&str]) -> (i32, String) {
    let o = Command::new(BIN).args(args).output().unwrap();
    (o.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn read(dir: &Path, p: &str) -> String {
    std::fs::read_to_string(dir.join(p)).unwrap()
}

fn change(dir: &Path, args: &[&str]) -> (i32, String) {
    let mut all = vec![args[0], dir.to_str().unwrap()];
    all.extend(&args[1..]);
    nerva(&all)
}

fn passes(dir: &Path) {
    let (code, out) = nerva(&["test", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_contract_operation_changes_with_its_implementations_and_callers_and_back() {
    let dir = project("op");
    let (code, out) = change(&dir, &["add-param", "Store.save", "fee: Cents", "--value=Cents(2)"]);
    assert_eq!(code, 0, "{out}");
    // the type's module is imported where the new signature and value need it; the comment survives
    for p in ["domain/store.nrv", "infra/mem.nrv", "domain/shop.nrv"] {
        assert!(read(&dir, p).contains("import domain.money"), "{p}: {}", read(&dir, p));
    }
    let app = read(&dir, "domain/shop.nrv");
    assert!(app.contains("// the order") && app.contains("o: Order(id)") && app.contains("fee: Cents(2)"), "{app}");
    passes(&dir);
    let (code, out) = change(&dir, &["remove-param", "Store.save", "fee"]);
    assert_eq!(code, 1, "the removed value is a call: {out}");
    passes(&dir);
}

#[test]
fn refusals_write_nothing() {
    let dir = project("refuse");
    let before = [read(&dir, "domain/shop.nrv"), read(&dir, "infra/mem.nrv"), read(&dir, "domain/types.nrv")];
    for args in [
        &["add-param", "Shop.double", "by: integer", "--value=1"][..], // passed by name to `map`
        &["add-param", "Mem.save", "x: integer", "--value=1"],         // implements an operation
        &["add-param", "Shop.buy", "x: integer"],                      // callers, no value
        &["add-param", "Shop.buy", "x: integer", "--value=\"a\""],     // wrong type
        &["remove-field", "Order", "id"],                              // still read
        &["remove", "Shop.double"],
        &["remove", "Store"],
    ] {
        let (code, out) = change(&dir, args);
        assert_eq!(code, 1, "{args:?}: {out}");
        assert!(out.contains("nothing was written"), "{args:?}: {out}");
    }
    assert_eq!(before, [read(&dir, "domain/shop.nrv"), read(&dir, "infra/mem.nrv"), read(&dir, "domain/types.nrv")]);
    assert_eq!(change(&dir, &["add-field", "Order"]).0, 2);
}

#[test]
fn a_field_is_added_to_every_construction_and_dry_run_writes_nothing() {
    let dir = project("field");
    let args = ["add-field", "Order", "note: text", "--value=\"x\"", "--dry-run"];
    assert_eq!(change(&dir, &args).0, 0);
    assert_eq!(read(&dir, "domain/types.nrv"), TYPES);
    assert_eq!(change(&dir, &args[..4]).0, 0);
    assert!(read(&dir, "domain/shop.nrv").contains("note: \"x\""));
    passes(&dir);
    let (code, out) = change(&dir, &["remove-field", "Order", "note"]);
    assert_eq!(code, 0, "{out}");
    assert!(!read(&dir, "domain/shop.nrv").contains("note"));
    passes(&dir);
}

#[test]
fn removing_the_last_tested_function_deletes_its_test_file() {
    let dir = project("remove");
    std::fs::write(dir.join("domain/lone.nrv"), "class Lone {\n\n  fn f() -> integer {\n    1\n  }\n\n  fn g() -> integer {\n    2\n  }\n\n}\n").unwrap();
    std::fs::write(dir.join("tests/domain/lone.nrvt"), "import domain.lone\n\ntest for Lone {\n\n  test fn f \"one\" {\n    assert Lone.f() == 1\n  }\n\n}\n").unwrap();
    let (code, out) = change(&dir, &["remove", "Lone.f"]);
    assert_eq!(code, 0, "{out}");
    assert!(!dir.join("tests/domain/lone.nrvt").exists() && !read(&dir, "domain/lone.nrv").contains("fn f"));
    passes(&dir);
}
