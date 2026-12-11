//! `http_serve` passes the raw query string to a handler that declares a fifth parameter; the path never carries it,
//! and 3- and 4-parameter handlers keep working.
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn start(handler_params: &str, body: &str, port: u16) -> Server {
    serve(handler_params, body, port, "Api.handle", false)
}

/// `handler` is the source text of the handler argument: `Api.handle` (a reference) or `\"Api.handle\"` (text, W0714).
fn serve(handler_params: &str, body: &str, port: u16, handler: &str, built: bool) -> Server {
    let dir = std::env::temp_dir().join(format!("nerva-http-query-{}-{port}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = format!(
        "import std.http\n\nclass Main {{\n  fn main() needs Http {{ http_serve({port}, {handler}, 0) }}\n}}\n\nclass Api {{\n  fn handle({handler_params}) -> HttpResponse {{ HttpResponse(200, {body}) }}\n}}\n"
    );
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let child = if built {
        let bin = dir.join("server");
        let st = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap();
        assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stderr));
        Command::new(&bin).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
    } else {
        Command::new(env!("CARGO_BIN_EXE_nerva")).args(["run", dir.to_str().unwrap()]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
    };
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Server(child);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("server did not listen");
}

fn get(port: u16, target: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
}

#[test]
fn five_parameter_handler_gets_the_query() {
    let _s = start("method: text, path: text, body: text, auth: text, query: text", "path + \"|\" + query", 18771);
    assert_eq!(get(18771, "/tasks?done=true&priority=low"), "/tasks|done=true&priority=low");
}

#[test]
fn no_query_means_empty_and_four_parameters_still_work() {
    let _a = start("method: text, path: text, body: text, auth: text, query: text", "path + \"|\" + query", 18772);
    assert_eq!(get(18772, "/tasks"), "/tasks|");
    let _b = start("method: text, path: text, body: text, auth: text", "path", 18773);
    assert_eq!(get(18773, "/tasks?x=1"), "/tasks");
}

#[test]
fn reference_handler_serves_in_a_built_binary_and_the_text_form_still_works() {
    let params = "method: text, path: text, body: text, auth: text, query: text";
    let _a = serve(params, "path + \"|\" + query", 18774, "Api.handle", true);
    assert_eq!(get(18774, "/tasks?a=1"), "/tasks|a=1");
    let _b = serve(params, "path + \"|\" + query", 18775, "\"Api.handle\"", false);
    assert_eq!(get(18775, "/tasks?a=1"), "/tasks|a=1");
}
