//! Typed JSON (RFC-043): `to_json`, `from_json`, `from_json_list`; interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json

type Kind = Open | Done

type Tag = text

type Card { id: integer, title: text, kind: Kind, due: Option<text>, tags: List<Tag>, price: decimal }

class Main {
  fn show(r: Result<Card, text>) -> text {
    match r {
      Ok(c) => Json.encode(c),
      Err(e) => "ERR " + e,
    }
  }

  fn main() needs Console {
    print(Json.encode(Card(1, "a \"q\"", Open, None, [Tag("x")], 1.50)))
    print(Main.show(Json.decode("{\"id\":1,\"title\":\"t\",\"kind\":\"Done\",\"due\":null,\"tags\":[\"a\"],\"price\":2.5}", Card)))
    print(Main.show(Json.decode("{\"id\":\"1\"}", Card)))
    print(Main.show(Json.decode("{\"id\":1,\"id\":2}", Card)))
    print(Main.show(Json.decode("{\"id\":1,\"title\":\"t\",\"kind\":\"Nope\",\"tags\":[],\"price\":1}", Card)))
    print(Main.show(Json.decode("{\"id\":1,\"title\":\"t\",\"kind\":\"Open\",\"tags\":[],\"price\":1,\"x\":1}", Card)))
    match Json.decode_list("[{\"id\":1,\"title\":\"t\",\"kind\":\"Open\",\"tags\":[],\"price\":1}]", Card) {
      Ok(cs) => print(Json.encode(cs)),
      Err(e) => print(e),
    }
  }
}
"#;

const EXPECTED: &str = "{\"id\":1,\"title\":\"a \\\"q\\\"\",\"kind\":\"Open\",\"due\":null,\"tags\":[\"x\"],\"price\":1.5}\n\
{\"id\":1,\"title\":\"t\",\"kind\":\"Done\",\"due\":null,\"tags\":[\"a\"],\"price\":2.5}\n\
ERR $.id: expected integer, found text\n\
ERR duplicate key `id` at line 1 column 15\n\
ERR $.kind: `Nope` is not one of Open, Done\n\
ERR $: unknown field `x` for Card\n\
[{\"id\":1,\"title\":\"t\",\"kind\":\"Open\",\"due\":null,\"tags\":[],\"price\":1}]\n";

fn project(tag: &str, main: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-json-typed-{tag}"));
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
fn typed_json_runs_and_builds_alike() {
    let dir = project("run", MAIN);
    assert_eq!(out(Command::new(BIN).arg("run").arg(&dir)), EXPECTED);
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), EXPECTED);
    let _ = std::fs::remove_dir_all(&dir);
}

fn check_json(tag: &str, src: &str) -> String {
    let dir = project(tag, src);
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_type_with_no_json_form_or_a_value_as_the_type_is_refused() {
    let class = check_json("class", "import std.json\nclass Box {\n  field value: integer\n}\nclass Main {\n  fn f(b: Box) -> text { Json.encode(b) }\n}\n");
    assert!(class.contains("E0201"), "{class}");
    let secret = check_json("secret", "import std.json\nclass Main {\n  fn f(s: Secret) -> text { Json.encode(s) }\n}\n");
    assert!(secret.contains("E0201"), "{secret}");
    let unknown = check_json("unknown", "import std.json\nclass Main {\n  fn f(t: text) -> Result<integer, text> { Json.decode(t, Nope) }\n}\n");
    assert!(unknown.contains("E0102"), "{unknown}");
    let loose = check_json("loose", "class Main {\n  fn f(t: text) -> text { std_to_json(t) }\n}\n");
    assert!(loose.contains("E0101"), "{loose}");
    let value = check_json("value", "import std.json\nclass Main {\n  fn f(t: text) -> Result<integer, text> { Json.decode(t, 1) }\n}\n");
    assert!(value.contains("E0201"), "{value}");
}
