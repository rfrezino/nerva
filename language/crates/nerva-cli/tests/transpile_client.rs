//! The HTTP client's success, error-status and unreachable paths on the native path print what the interpreter prints (RFC-014).
//! A stub server on a free port answers 200, an echo of the POST body, and 404.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

fn stub() -> (u16, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    // two runs (interpreter, native) of three requests each
    let h = std::thread::spawn(move || {
        for _ in 0..6 {
            let (mut s, _) = l.accept().unwrap();
            // read the whole request: the headers, then as many body bytes as Content-Length says (they may arrive apart)
            let mut data = vec![];
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).to_string();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let want = head.to_ascii_lowercase().lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                    if body.len() >= want || n == 0 {
                        break;
                    }
                } else if n == 0 {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&data).to_string();
            let (status, body) = if req.starts_with("GET /missing") {
                ("404 Not Found", "nope".to_string())
            } else if req.starts_with("POST") {
                ("200 OK", format!("echo:{}", req.rsplit("\r\n\r\n").next().unwrap()))
            } else {
                ("200 OK", "hello".to_string())
            };
            let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    (port, h)
}

#[test]
fn the_http_client_answers_like_the_interpreter() {
    let (port, h) = stub();
    let dir = std::env::temp_dir().join(format!("nerva-client-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = format!(
        "import std.webclient\n\nclass Main {{\n  fn main() needs Console, HttpClientOps {{\n    let base = \"http://127.0.0.1:{port}\"\n    Main.show(HttpClientOps.get(base + \"/ok\"))\n    Main.show(HttpClientOps.post(base + \"/p\", \"text/plain\", \"abc\"))\n    Main.show(HttpClientOps.get(base + \"/missing\"))\n  }}\n\n  fn show(r: Result<text, text>) needs Console {{\n    match r {{\n      Ok(b) => print(\"ok \" + b)\n      Err(e) => print(\"err \" + e)\n    }}\n  }}\n}}\n"
    );
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let nerva = env!("CARGO_BIN_EXE_nerva");
    let exe = dir.join("native");
    let interp = Command::new(nerva).arg("run").arg(&dir).output().unwrap();
    let b = Command::new(nerva).arg("build").arg(&dir).arg("--transpile").arg(format!("--out={}", exe.display())).output().unwrap();
    assert!(b.status.success(), "build: {}", String::from_utf8_lossy(&b.stderr));
    let native = Command::new(&exe).output().unwrap();
    h.join().unwrap();
    let (i, n) = (String::from_utf8_lossy(&interp.stdout).to_string(), String::from_utf8_lossy(&native.stdout).to_string());
    assert!(i.contains("hello") && i.contains("echo:abc") && i.contains("404"), "{i} {}", String::from_utf8_lossy(&interp.stderr));
    assert_eq!(n, i);
    let _ = std::fs::remove_dir_all(&dir);
}
