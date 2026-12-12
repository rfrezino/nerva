//! `tcp_serve` answers one text line per handler call, identically under `nerva run` and a built binary.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

/// `handler` is the source text of the handler argument: `Echo.reply` (a reference) or `"Echo.reply"` (text, E0613).
fn source(port: u16, handler: &str) -> String {
    format!("class Main {{\n  fn main() needs Net {{ tcp_serve({port}, {handler}, 0) }}\n}}\n\nclass Echo {{\n  fn reply(line: text) -> text {{ \"got \" + line }}\n}}\n")
}

fn wait(port: u16) {
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("server did not listen");
}

fn check(port: u16) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut r = BufReader::new(s.try_clone().unwrap());
    for (send, want) in [("one\n", "got one\n"), ("two\r\n", "got two\n")] {
        s.write_all(send.as_bytes()).unwrap();
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        assert_eq!(l, want);
    }
}

fn project(name: &str, port: u16, handler: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-tcp-{name}-{}-{port}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), source(port, handler)).unwrap();
    dir
}

#[test]
fn run_serves_lines() {
    let dir = project("run", 18781, "Echo.reply");
    let _s = Server(Command::new(env!("CARGO_BIN_EXE_nerva")).args(["run", dir.to_str().unwrap()]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
    wait(18781);
    check(18781);
}

#[test]
fn text_handler_is_e0613() {
    let dir = project("text", 18783, "\"Echo.reply\"");
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", "--read-only", dir.to_str().unwrap()]).output().unwrap();
    let t = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("E0613") && t.contains("Class.fn"), "{t}");
}

#[test]
fn built_binary_serves_lines() {
    let dir = project("build", 18782, "Echo.reply");
    let bin = dir.join("server");
    let st = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap();
    assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stderr));
    let _s = Server(Command::new(&bin).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
    wait(18782);
    check(18782);
}

#[test]
fn tcp_serve_without_net_is_rejected() {
    let dir = std::env::temp_dir().join(format!("nerva-tcp-needs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "class Main {\n  fn main() { tcp_serve(1, Echo.reply, 0) }\n}\n\nclass Echo {\n  fn reply(line: text) -> text { line }\n}\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", dir.to_str().unwrap()]).output().unwrap();
    let t = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(t.contains("E0301"), "{t}");
}
