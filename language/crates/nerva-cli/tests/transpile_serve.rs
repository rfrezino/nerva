//! `http_serve` and `tcp_serve` on the native path answer like the interpreter (RFC-014). Each program serves one
//! request on a free port; the same request goes to `nerva run` and to the built binary.
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn ask(port: u16, request: &[u8]) -> String {
    for _ in 0..100 {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) {
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            s.write_all(request).unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            return out;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("nothing listens on {port}");
}

fn finish(mut c: Child) {
    let _ = c.kill();
    let _ = c.wait();
}

fn both(name: &str, src: &str, request: impl Fn(u16) -> Vec<u8>, port_marker: &str) -> (String, String) {
    let dir = std::env::temp_dir().join(format!("nerva-serve-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let nerva = env!("CARGO_BIN_EXE_nerva");
    let exe = dir.join("native");
    let mut answers = vec![];
    for native in [false, true] {
        let port = free_port();
        std::fs::write(dir.join("main.nrv"), src.replace(port_marker, &port.to_string())).unwrap();
        let child = if native {
            let b = Command::new(nerva).arg("build").arg(&dir).arg("--transpile").arg(format!("--out={}", exe.display())).output().unwrap();
            assert!(b.status.success(), "build: {}", String::from_utf8_lossy(&b.stderr));
            Command::new(&exe).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
        } else {
            Command::new(nerva).arg("run").arg(&dir).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
        };
        answers.push(ask(port, &request(port)));
        finish(child);
    }
    let _ = std::fs::remove_dir_all(&dir);
    (answers.remove(0), answers.remove(0))
}

#[test]
fn http_serve_answers_like_the_interpreter() {
    let src = "import std.http\n\nclass Main {\n  fn main() needs Http { http_serve(port: PORT, handler: Main.handle, limit: 1) }\n\n  fn handle(method: text, path: text, body: text) -> HttpResponse {\n    HttpResponse(status: 201, body: method + \" \" + path + \" \" + body)\n  }\n}\n";
    let (interp, native) = both("http", src, |_| b"POST /a/b HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\nhi".to_vec(), "PORT");
    assert!(interp.starts_with("HTTP/1.1 201 Created") && interp.ends_with("POST /a/b hi"), "{interp}");
    assert_eq!(native, interp);
}

#[test]
fn tcp_serve_answers_like_the_interpreter() {
    let src = "class Main {\n  fn main() needs Net { tcp_serve(port: PORT, handler: Main.reply, limit: 1) }\n\n  fn reply(line: text) -> text { \"got \" + line }\n}\n";
    let (interp, native) = both("tcp", src, |_| b"hello\n".to_vec(), "PORT");
    // the server closes after the first connection ends: the client half-closes by dropping, so ask reads to EOF
    assert!(interp.starts_with("got hello"), "{interp}");
    assert_eq!(native, interp);
}
