//! Typed route table (`std.route`): `RouteOps` rows bound to handler signatures, `RouterOps.handle`; interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.route
import std.http

type Item { id: integer, name: text }
type NewItem { name: text }
type Token = text

class Api {
  fn get_item(id: integer) -> Result<Item, text> {
    if id == 7 { return Ok(Item(7, "seven")) }
    Err("404:no such item")
  }
  fn add(body: NewItem) -> Result<Item, text> { Ok(Item(1, body.name)) }
  fn kinds(kind: text, raw_body: text) -> Result<text, text> { Ok("[\"" + kind + "\"," + raw_body + "]") }
  fn secret(token: Token) -> Result<text, text> { Ok(raw(token)) }
  fn table() -> List<RouteEntry> {
    [RouteOps.get(path: "/items/:id", handler: Api.get_item, description: "one item", status: 200, raw: false), RouteOps.post(path: "/items", handler: Api.add, description: "add", status: 201, raw: false), RouteOps.get(path: "/secret", handler: Api.secret, description: "echo token", status: 200, raw: false), RouteOps.post(path: "/k/:kind(a=x|b=y)", handler: Api.kinds, description: "raw", status: 200, raw: true)]
  }
  fn show(method: text, path: text, body: text, auth: text) -> text {
    let r = RouterOps.handle(Api.table(), method, path, body, auth)
    to_text(r.status) + " " + r.body
  }
  fn code(method: text, path: text, body: text, auth: text) -> text {
    to_text(RouterOps.handle(Api.table(), method, path, body, auth).status)
  }
  fn main() needs Console {
    print(Api.show("GET", "/items/7", "", ""))
    print(Api.show("GET", "/items/8", "", ""))
    print(Api.code("GET", "/items/x", "", ""))
    print(Api.code("DELETE", "/items/7", "", ""))
    print(Api.code("GET", "/nope", "", ""))
    print(Api.show("POST", "/items", "{\"name\":\"a\"}", ""))
    print(Api.code("POST", "/items", "{}", ""))
    print(Api.show("GET", "/secret", "", "Bearer abc"))
    print(Api.show("POST", "/k/a", "{\"x\":1}", ""))
    print(Api.code("POST", "/k/c", "", ""))
  }
}
"#;

fn project(tag: &str, main: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-route-table-{tag}"));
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
fn routes_run_and_build_alike() {
    let want = "200 {\"id\":7,\"name\":\"seven\"}\n404 {\"error\":\"no such item\"}\n422\n405\n404\n201 {\"id\":1,\"name\":\"a\"}\n422\n200 \"abc\"\n200 [\"x\",{\"x\":1}]\n404\n";
    let dir = project("run", MAIN);
    assert_eq!(out(Command::new(BIN).arg("run").arg(&dir)), want);
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), want);
    let _ = std::fs::remove_dir_all(&dir);
}

fn check_json(tag: &str, body: &str) -> String {
    let src = format!("import std.route\nclass Api {{\n  fn a(id: integer) -> Result<text, text> {{ Ok(\"x\") }}\n  fn two(a: text, b: text) -> Result<text, text> {{ Ok(a) }}\n  fn plain(id: integer) -> text {{ \"x\" }}\n  fn t(p: text) -> RouteEntry {{ {body} }}\n}}\n");
    let dir = project(tag, &src);
    let o = Command::new(BIN).args(["check", dir.to_str().unwrap(), "--read-only", "--format=json"]).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_route_that_does_not_fit_its_handler_is_refused() {
    assert!(check_json("lit", "RouteOps.get(path: p, handler: Api.a, description: \"d\", status: 200, raw: false)").contains("E0630"));
    assert!(check_json("param", "RouteOps.get(path: \"/x/:nope\", handler: Api.a, description: \"d\", status: 200, raw: false)").contains("E0631"));
    assert!(check_json("body", "RouteOps.post(path: \"/x\", handler: Api.two, description: \"d\", status: 200, raw: false)").contains("E0632"));
    assert!(check_json("result", "RouteOps.get(path: \"/x/:id\", handler: Api.plain, description: \"d\", status: 200, raw: false)").contains("E0201"));
}

#[test]
fn routes_lists_the_table() {
    let dir = project("list", MAIN);
    let o = out(Command::new(BIN).args(["routes", dir.to_str().unwrap(), "--format=json"]));
    let _ = std::fs::remove_dir_all(&dir);
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    let r = v["result"]["routes"].as_array().unwrap();
    assert_eq!(r.len(), 4, "{o}");
    let post = r.iter().find(|x| x["method"] == "POST").unwrap();
    assert_eq!((post["status"].as_i64(), post["takes"][0]["from"].as_str()), (Some(201), Some("body")));
    let secret = r.iter().find(|x| x["path"] == "/secret").unwrap();
    assert_eq!(secret["takes"][0]["from"], "token");
}

#[test]
fn routes_writes_openapi() {
    let dir = project("openapi", MAIN);
    let o = out(Command::new(BIN).args(["routes", dir.to_str().unwrap(), "--format=openapi"]));
    let _ = std::fs::remove_dir_all(&dir);
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["openapi"], "3.0.3");
    assert_eq!(v["paths"]["/items/{id}"]["get"]["parameters"][0]["schema"]["type"], "integer");
    assert!(v["paths"]["/items"]["post"]["responses"]["201"].is_object(), "{o}");
    assert_eq!(v["paths"]["/secret"]["get"]["security"][0]["bearer"], serde_json::json!([]));
}
