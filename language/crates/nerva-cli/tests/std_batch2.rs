//! RFC-043 second batch: `Json.pretty`, `FmtOps`, `CsvOps`, `Map` with `MapOps`, `Set` with `SetOps`.
//! Interpreter and built binary agree; the checker refuses a bad key and a non-map.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json
import std.fmt
import std.csv
import std.map
import std.set

type Kind = Open | Done

type Stock { counts: Map<text, integer>, tags: Set<text> }

class Lab {
  fn t(r: Result<text, text>) -> text {
    match r {
      Ok(v) => "ok:" + v + "|",
      Err(e) => "err:" + e + "|",
    }
  }

  fn rows(r: Result<List<List<text>>, text>) -> text {
    match r {
      Ok(v) => Json.encode(v) + "|",
      Err(e) => "err:" + e + "|",
    }
  }

  fn pretty() -> text { Lab.t(Json.pretty("{\"b\":1.50,\"a\":[1,2],\"e\":{}}")) + Lab.t(Json.pretty("{\"a\":1,\"a\":2}")) }

  fn fmt() -> text {
    Lab.t(FmtOps.fixed(1.255, 2)) + Lab.t(FmtOps.fixed(-2.5, 0)) + Lab.t(FmtOps.fixed(1.5, 19)) + FmtOps.thousands(1234567, ",") + " " + FmtOps.thousands(-999, ",")
  }

  fn csv() -> text {
    Lab.rows(CsvOps.parse("a,\"b,c\"\n1,2\n")) + CsvOps.write([["a", "b,c"], ["1", "say \"hi\""]]) + Lab.rows(CsvOps.parse("\"x"))
  }

  fn maps() -> text {
    let m = MapOps.set(MapOps.set(MapOps.new(), "b", 2), "a", 1)
    Json.encode(m) + to_text(MapOps.count(m)) + Json.encode(MapOps.get(m, "a")) + Json.encode(MapOps.get(m, "z")) + Json.encode(MapOps.keys(MapOps.remove(m, "a"))) + Json.encode(MapOps.set(MapOps.new(), Done, 5))
  }

  fn sets() -> text {
    let s = SetOps.add(SetOps.add(SetOps.add(SetOps.new(), 3), 1), 3)
    Json.encode(SetOps.items(SetOps.union(s, SetOps.add(SetOps.new(), 2)))) + to_text(SetOps.count(s)) + Json.encode(SetOps.items(SetOps.difference(s, SetOps.add(SetOps.new(), 1))))
  }

  fn decoded() -> text {
    match Json.decode("{\"counts\":{\"x\":3},\"tags\":[\"p\",\"q\"]}", Stock) {
      Ok(st) => Json.encode(st) + to_text(MapOps.count(st.counts)),
      Err(e) => e,
    }
  }

  fn duplicate() -> text {
    match Json.decode("{\"counts\":{},\"tags\":[\"p\",\"p\"]}", Stock) {
      Ok(st) => Json.encode(st),
      Err(e) => e,
    }
  }

  fn main() needs Console {
    print(Lab.pretty())
    print(Lab.fmt())
    print(Lab.csv())
    print(Lab.maps())
    print(Lab.sets())
    print(Lab.decoded())
    print(Lab.duplicate())
  }
}
"#;

fn project(tag: &str, main: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch2-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), main).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = project("run", MAIN);
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        "ok:{\n  \"b\": 1.50,\n  \"a\": [\n    1,\n    2\n  ],\n  \"e\": {}\n}|err:duplicate key `a` at line 1 column 13|",
        "ok:1.26|ok:-3|err:cannot show 19 places (0 to 18) or the value is too large|1,234,567 -999",
        "[[\"a\",\"b,c\"],[\"1\",\"2\"]]|a,\"b,c\"\n1,\"say \"\"hi\"\"\"\nerr:line 1: unterminated quote|",
        "{\"a\":1,\"b\":2}21null[\"b\"]{\"Done\":5}",
        "[1,2,3]2[3]",
        "{\"counts\":{\"x\":3},\"tags\":[\"p\",\"q\"]}1",
        "$.tags[1]: duplicate Set item",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want, "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

fn check_json(tag: &str, body: &str) -> String {
    let dir = project(tag, &format!("import std.map\nimport std.set\ntype P {{ x: integer }}\nclass Main {{\n  {body}\n}}\n"));
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_bad_key_or_a_non_collection_is_refused() {
    let key = check_json("key", "fn f() -> integer { MapOps.count(MapOps.set(MapOps.new(), [1], 1)) }");
    let rec = check_json("rec", "fn f() -> integer { MapOps.count(MapOps.set(MapOps.new(), P(1), 1)) }");
    assert!(!rec.contains("\"E02"), "a record of keys is a key: {rec}");
    assert!(key.contains("E0201"), "{key}");
    let not_map = check_json("notmap", "fn f() -> integer { MapOps.count(5) }");
    assert!(not_map.contains("E0201"), "{not_map}");
    let wrong = check_json("wrong", "fn f() -> Option<text> { MapOps.get(MapOps.set(MapOps.new(), \"a\", 1), \"a\") }");
    assert!(wrong.contains("E0201"), "{wrong}");
    let mixed = check_json("mixed", "fn f() -> integer { SetOps.count(SetOps.add(SetOps.add(SetOps.new(), 1), \"a\")) }");
    assert!(mixed.contains("E0201"), "{mixed}");
    let ok = check_json("ok", "fn f(m: Map<text, integer>) -> integer { MapOps.count(m) }");
    assert!(!ok.contains("\"E02"), "{ok}");
}
