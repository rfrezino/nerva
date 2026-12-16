//! RFC-043 eighth batch: record keys in `Map`/`Set`, the `Json` path API (`at`, typed readers, `set_at`, `remove_at`, `merge`, `compact`),
//! and the old `json_*` built-ins are gone. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json
import std.map
import std.set
import std.list

type Pt { x: integer, y: integer }
type Dot { id: integer, x: integer, y: integer }

class Lab {
  fn at(d: Dot) -> Pt { Pt(d.x, d.y) }

  fn o(v: Option<text>) -> text {
    match v {
      Some(x) => "some:" + x + " ",
      None => "none ",
    }
  }

  fn b(v: bool) -> text { if v { "T" } else { "F" } }

  fn rt(r: Result<text, text>) -> text {
    match r {
      Ok(v) => "ok:" + v + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn ro(r: Result<Option<text>, text>) -> text {
    match r {
      Ok(Some(v)) => "ok:some:" + v + " ",
      Ok(None) => "ok:none ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn roi(r: Result<Option<integer>, text>) -> text {
    match r {
      Ok(Some(v)) => "ok:some:" + to_text(v) + " ",
      Ok(None) => "ok:none ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn rod(r: Result<Option<decimal>, text>) -> text {
    match r {
      Ok(Some(v)) => "ok:some:" + decimal_to_text(v) + " ",
      Ok(None) => "ok:none ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn rob(r: Result<Option<bool>, text>) -> text {
    match r {
      Ok(Some(v)) => "ok:some:" + Lab.b(v) + " ",
      Ok(None) => "ok:none ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn rol(r: Result<Option<List<text>>, text>) -> text {
    match r {
      Ok(Some(v)) => "ok:some:" + Json.encode(v) + " ",
      Ok(None) => "ok:none ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn doc() -> text { "{\"a\":{\"b\":[10,{\"c\":\"x\"}],\"n\":null,\"d\":\"2.25\",\"t\":true},\"k\":\"v\"}" }

  fn keyed() -> text {
    let s = SetOps.add(SetOps.add(SetOps.add(SetOps.new(), Pt(2, 1)), Pt(1, 5)), Pt(1, 2))
    let m = MapOps.set(MapOps.set(MapOps.new(), Pt(1, 1), "a"), Pt(0, 9), "b")
    let g = ListOps.group_by([Dot(1, 1, 1), Dot(2, 1, 1), Dot(3, 2, 2)], Lab.at)
    Json.encode(SetOps.items(s)) + " " + Lab.b(SetOps.has(s, Pt(1, 5))) + " " + to_text(SetOps.count(SetOps.add(s, Pt(1, 5)))) + " " + Lab.o(MapOps.get(m, Pt(0, 9))) + Json.encode(MapOps.keys(m)) + " " + to_text(MapOps.count(g))
  }

  fn reads() -> text {
    let d = Lab.doc()
    Lab.ro(Json.at(d, "a.b[1]")) + Lab.ro(Json.text_at(d, "a.b[1].c")) + Lab.roi(Json.integer_at(d, "a.b[0]")) + Lab.roi(Json.integer_at(d, "k")) + Lab.rod(Json.decimal_at(d, "a.d")) + Lab.rob(Json.bool_at(d, "a.t")) + Lab.ro(Json.text_at(d, "a.n")) + Lab.ro(Json.text_at(d, "zz.q")) + Lab.roi(Json.length_at(d, "a.b")) + Lab.roi(Json.length_at(d, "k")) + Lab.roi(Json.length_at(d, "a")) + Lab.rol(Json.keys_at(d, "a")) + Lab.rol(Json.keys_at(d, "k")) + Lab.ro(Json.at(d, "a["))
  }

  fn edits() -> text {
    Lab.rt(Json.set_at("{\"a\":[1]}", "a[1]", "2")) + Lab.rt(Json.set_at("{}", "x.y", "\"s\"")) + Lab.rt(Json.set_at("{\"a\":[1]}", "a[5]", "1")) + Lab.rt(Json.remove_at("{\"a\":1,\"b\":2}", "a")) + Lab.rt(Json.remove_at("{}", "")) + Lab.rt(Json.merge("{\"a\":1,\"b\":2}", "{\"a\":null,\"c\":3}")) + Lab.rt(Json.compact("{ \"b\": 1, \"a\": [ 1 , 2 ] }"))
  }

  fn main() needs Console {
    print(Lab.keyed())
    print(Lab.reads())
    print(Lab.edits())
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch8-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = project("run");
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        r#"[{"x":1,"y":2},{"x":1,"y":5},{"x":2,"y":1}] T 3 some:b [{"x":0,"y":9},{"x":1,"y":1}] 2"#,
        r#"ok:some:{"c":"x"} ok:some:x ok:some:10 err:$.k: expected integer, found text ok:some:2.25 ok:some:T ok:none ok:none ok:some:2 ok:some:1 ok:some:4 ok:some:["b","d","n","t"] err:$.k: expected object, found text err:bad path `a[`: expected `]` "#,
        r#"ok:{"a":[1,2]} ok:{"x":{"y":"s"}} err:index 5 is past the end of a list of 1 ok:{"b":2} err:cannot remove the whole document ok:{"b":2,"c":3} ok:{"a":[1,2],"b":1} "#,
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want);
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

fn refuses(src: &str, needle: &str) {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch8-neg-{}", needle.len()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let o = Command::new(BIN).arg("check").arg(&dir).output().unwrap();
    let all = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!o.status.success() && all.contains(needle), "{all}");
}

#[test]
fn the_old_json_builtins_are_gone() {
    refuses("class Main {\n  fn f() -> Option<text> { json_get(\"{}\", \"a\") }\n}\n", "json_get");
}

#[test]
fn a_map_keyed_by_a_record_has_no_json_form() {
    refuses("import std.json\nimport std.map\n\ntype Pt { x: integer }\n\nclass Main {\n  fn f() -> text { Json.encode(MapOps.set(MapOps.new(), Pt(1), \"a\")) }\n}\n", "keyed by a record");
}

#[test]
fn a_record_key_needs_key_fields() {
    refuses("import std.set\n\ntype P { x: decimal }\n\nclass Main {\n  fn f() -> integer { SetOps.count(SetOps.add(SetOps.new(), P(1.5))) }\n}\n", "E0201");
}
