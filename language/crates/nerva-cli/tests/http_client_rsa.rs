//! RFC-050: `HttpClientOps` (a real request, a test double) and `HashOps.rsa_verify_sha256`.
//! Interpreter and built binary agree.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");
const N: &str = "0gPwjHExH04DXVpYuYypPKAT-Kj2ds1BPJcyGVl78Ipa94BLmTFNgxPLKsLKCEFOZ02q1og1fQAZf7mPF8plBwjvL56J3_vx2LXBSQHbu68Jp9_THJwZ7LrIzrSbjCnsUxJs76lAE_s6OlsnMWSh1Z_Zjk5ErEfkWgR22blzHhbaEykzGXxjxq_8PSs4i7ApGQqfvGQMjpENDTFda7fgcIdNjg0b8CpZS5xDIIHzJ54w7ywPK-cGYXv_42UBD7az0uYvE9fJjVHKiNXVoJKRyWqKc_XFjEPq8JZhQBqrT3H8OZSHGbIDXNLYunt1tNMhLdbuj6LKV0ijkGiYmNEPOQ";
const SIG: &str = "0LOtWW3wVcHeRzldxEYZv_dkPTYHyLUtUttpsDZ9YsBNomYwEKS2XQfw9R56aZ7BXk05YCa7PL0yQjS-cu8V9Fhr8QUwl40Y0d4evh2KbQwXSfG0GKC6PAg6gcdL5-K5fQQzkaUWKXoGGjGJalZjEefAgCSle5qk7-lCXkmiVhdTUWHKflWWLE9Sf-8ROf_8ngpHeYn1tv8VYx8MH-RgrU1N05GrgWFLhpZ5-jruajC4JfIHZ0YbV5Rsuqs5IwVS7s5f313U6pI_DzOdU0rZvnl_rOdo2ISh3k4e9RvxFx0UvqIJET2KtYr3b0crg0krAaxm7GRdBXgEF0nJYYIqxw";

// A one-answer server: GET /ok is 200 "pong", POST /echo answers with the body it got, anything else is 404.
fn serve() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut buf = [0u8; 4096];
            let mut n = s.read(&mut buf).unwrap();
            // headers and body can arrive in separate segments: read the body the request promises before answering
            loop {
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let want = head.to_lowercase().split("content-length:").nth(1).and_then(|r| r.trim_start().split("\r\n").next()?.parse::<usize>().ok()).unwrap_or(0);
                let have = head.split("\r\n\r\n").nth(1).map_or(0, str::len);
                if !head.contains("\r\n\r\n") || have < want {
                    match s.read(&mut buf[n..]) {
                        Ok(m) if m > 0 => n += m,
                        _ => break,
                    }
                } else {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let (status, body) = if req.starts_with("GET /ok") {
                ("200 OK", "pong".to_string())
            } else if req.starts_with("POST /echo") {
                ("200 OK", format!("{}|{}", req.contains("content-type: text/plain") || req.contains("Content-Type: text/plain"), req.rsplit("\r\n\r\n").next().unwrap_or("")))
            } else {
                ("404 Not Found", "gone".to_string())
            };
            let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    port
}

fn main_src(port: u16) -> String {
    format!(
        r#"import std.webclient
import std.hash

class Main {{
  fn show(r: Result<text, text>) -> text {{
    match r {{
      Ok(v) => "ok:" + v,
      Err(e) => "err:" + e,
    }}
  }}

  fn verdict(r: Result<bool, text>) -> text {{
    match r {{
      Ok(b) => if b {{ "true" }} else {{ "false" }},
      Err(e) => "err:" + e,
    }}
  }}

  fn main() needs Console, HttpClientOps, HttpClient {{
    print(Main.show(HttpClientOps.get("http://127.0.0.1:{port}/ok")))
    print(Main.show(HttpClientOps.get("http://127.0.0.1:{port}/nope")))
    print(Main.show(HttpClientOps.post("http://127.0.0.1:{port}/echo", "text/plain", "hi")))
    print(Main.verdict(HashOps.rsa_verify_sha256("{N}", "AQAB", "hello.world", "{SIG}")))
    print(Main.verdict(HashOps.rsa_verify_sha256("{N}", "AQAB", "hello.worle", "{SIG}")))
    print(Main.verdict(HashOps.rsa_verify_sha256("{N}", "AQAB", "hello.world", "not base64url!")))
  }}
}}
"#
    )
}

const TESTS: &str = r#"import main
import std.webclient

test for Main {
  // Main.show is the one pure helper the test reaches.
  test "The client answers from the double" {
    bind HttpClient to FixedHttpClient("https://x.test/keys=[1]\nhttps://x.test/other=2")
    assert Main.show(HttpClientOps.get("https://x.test/keys")) == "ok:[1]"
    assert HttpClientOps.post("https://x.test/other", "text/plain", "b") == Ok("2")
    assert HttpClientOps.get("https://x.test/none") == Err("https://x.test/none: no answer is set for this url")
  }
}
"#;

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn client_and_rsa_run_test_and_build_agree() {
    let dir = std::env::temp_dir().join(format!("nerva-httpc-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), main_src(serve())).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), TESTS).unwrap();
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(run, "ok:pong\nerr:404: gone\nok:true|hi\ntrue\nfalse\nerr:signature: ` ` is not a base64 character\n");
    assert!(out(Command::new(BIN).arg("test").arg(&dir)).contains("1 passed, 0 failed"));
    let bin = dir.join("prog.bin");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(&bin)), run);
    let _ = std::fs::remove_dir_all(&dir);
}
