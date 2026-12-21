//! Generic functions and record types (RFC-059): `fn first<T>(xs: List<T>) -> Option<T>` and `type Pair<A, B>`.
//! The type arguments are inferred at each call; the program behaves the same under `nerva run`, `nerva test` and a
//! built binary; a type parameter is opaque inside its function.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"type Pair<A, B> { left: A, right: B }

class Main {
  fn both<T>(a: T, b: T) -> List<T> { [a, b] }

  fn first<T>(xs: List<T>) -> Option<T> { get(xs, 0) }

  fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A> { Pair(left: p.right, right: p.left) }

  fn ident<T>(x: T) -> T { x }

  fn main() needs Console {
    let p = Pair(left: 1, right: "one")
    let q = Main.swap(p)
    print(q.left + "!")
    print(to_text(q.right + 1))
    let moved = Pair(..p, left: 5)
    print(to_text(moved.left))
    print(to_text(Main.first([7, 8]) ?? 0))
    print(Main.first(["a", "b"]) ?? "none")
    print(to_text(count(Main.both(1, 2))))
    print(to_text(fold(items: map(items: [1, 2, 3], f: Main.ident), init: 0, f: Main.plus)))
  }

  fn plus(acc: integer, n: integer) -> integer { acc + n }
}
"#;

const OUT: &str = "one!\n2\n5\n7\na\n2\n6\n";

const TESTS: &str = r#"import main

test for Main {
  test "first reads the element type from the list" {
    assert Main.first([4, 5]) == Some(4)
    assert Main.first(["x"]) == Some("x")
  }

  test "an empty list has no first element" {
    let empty: List<integer> = []
    assert Main.first(empty) == None
  }

  test "swap exchanges the two fields and their types" {
    let s = Main.swap(Pair(left: 1, right: "a"))
    assert s.left == "a"
    assert s.right == 1
  }

  test "a record update keeps the type arguments" {
    let p = Pair(left: 1, right: "a")
    assert Pair(..p, left: 2).left == 2
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_test_and_build_agree() {
    let dir = std::env::temp_dir().join(format!("nerva-generics-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, OUT);
    let t = run(Command::new(BIN).arg("test").arg(&dir));
    assert!(t.ends_with("4 passed, 0 failed\n"), "{t}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    // the formatter keeps the parameter lists
    let src = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    assert!(src.contains("type Pair<A, B> {\n  left: A,\n  right: B,\n}") && src.contains("fn swap<A, B>(p: Pair<A, B>)"), "{src}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn check(tag: &str, source: &str) -> String {
    let dir = std::env::temp_dir().join(format!("nerva-generics-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), source).unwrap();
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn misuse_of_type_parameters_is_refused() {
    let opaque = check("opaque", "class Main {\n\n  fn plus<T>(x: T) -> T { x + x }\n\n}\n");
    assert!(opaque.contains("E0201"), "{opaque}");
    let wrong_field = check("field", "type Pair<A, B> {\n  left: A,\n  right: B,\n}\n\nclass Main {\n\n  fn f() -> integer {\n    let p = Pair(left: \"a\", right: 2)\n    p.left + 1\n  }\n\n}\n");
    assert!(wrong_field.contains("E0201"), "{wrong_field}");
    let unknown = check("unknown", "class Main {\n\n  fn f(x: U) -> integer { 1 }\n\n}\n");
    assert!(unknown.contains("E0102") && unknown.contains("unknown type `U`"), "{unknown}");
    let on_enum = check("enum", "type Kind<T> = A | B\n");
    assert!(on_enum.contains("E0001"), "{on_enum}");
    let in_contract = check("contract", "contract Store {\n  fn get<T>(x: T) -> T\n}\n");
    assert!(in_contract.contains("E0001") && in_contract.contains("type parameters"), "{in_contract}");
    let twice = check("twice", "class Main {\n  fn f<T, T>(x: T) -> T { x }\n}\n");
    assert!(twice.contains("E0103"), "{twice}");
    let ok = check("ok", "class Main {\n\n  fn id<T>(x: T) -> T { x }\n\n}\n");
    assert!(!ok.contains("\"E0"), "{ok}");
}
