//! `bytes` past the file system (RFC-058): `HashOps` over octets, `HttpClientOps.get_bytes` / `post_bytes` against a
//! real server, `HttpReply.bytes` served to a real client, the test double, and a user implementation of `BytesOps`.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-bytes-io-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, body) in files {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    dir
}

fn build(dir: &std::path::Path) -> std::path::PathBuf {
    let bin = dir.join("prog.bin");
    out(Command::new(BIN).arg("build").arg(dir).arg(format!("--out={}", bin.display())));
    bin
}

// Octets 0x00 0xff 0x10 are not text: they only survive if nothing on the way turns them into text.
const HASH_MAIN: &str = r#"import std.bytes
import std.hash
import std.result

class Main {
  fn main() needs Console {
    let abc = BytesOps.from_text("abc")
    print(HashOps.sha256_bytes(abc))
    print(if HashOps.sha256_bytes(abc) == HashOps.sha256("abc") { "same as text" } else { "differs" })
    print(HashOps.sha512_bytes(abc))
    print(to_text(HashOps.crc32_bytes(BytesOps.from_text("123456789"))))
    print(to_text(HashOps.crc32_bytes(ResultOps.unwrap_or(BytesOps.from_list([255]), abc))))
    print(HashOps.hmac_sha256_bytes(BytesOps.from_text("Jefe"), BytesOps.from_text("what do ya want for nothing?")))
  }
}
"#;

#[test]
fn hash_over_bytes_matches_known_vectors_in_run_and_build() {
    // Vectors: FIPS 180 "abc" for SHA-256 and SHA-512, the CRC-32 check value of "123456789" (0xcbf43926), the CRC-32
    // of the single octet 0xff (0xff000000), and RFC 4231 test case 2 for HMAC-SHA-256.
    let want = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\nsame as text\nddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f\n3421780262\n4278190080\n5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843\n";
    let main = HASH_MAIN.replace("ResultOps.unwrap_or(BytesOps.from_list([255]), abc)", "ResultOps.unwrap_or(BytesOps.from_list([255]), abc)").replace("import std.hash", "import std.hash\nimport std.result");
    let dir = project("hash", &[("main.nrv", &main)]);
    assert_eq!(out(Command::new(BIN).arg("run").arg(&dir)), want);
    assert_eq!(out(&mut Command::new(build(&dir))), want);
    let _ = std::fs::remove_dir_all(&dir);
}

// GET /blob answers 00 ff 10 8a; POST /echo answers the octets it got.
fn client_server() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let (head_end, want) = loop {
                let n = s.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..at]).to_lowercase();
                    let want = head.split("content-length:").nth(1).and_then(|r| r.split("\r\n").next()?.trim().parse::<usize>().ok()).unwrap_or(0);
                    if buf.len() >= at + 4 + want || n == 0 {
                        break (at + 4, want);
                    }
                }
            };
            let body: Vec<u8> = if buf.starts_with(b"GET /blob") { vec![0, 255, 16, 138] } else { buf[head_end..head_end + want].to_vec() };
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
            let _ = s.write_all(&body);
        }
    });
    port
}

#[test]
fn client_keeps_the_octets_and_text_get_refuses_them() {
    let port = client_server();
    let main = format!(
        r#"import std.bytes
import std.webclient

class Main {{
  fn show(r: Result<bytes, text>) -> text {{
    match r {{
      Ok(b) => "ok:" + BytesOps.hex(b),
      Err(e) => "err:" + e,
    }}
  }}

  fn main() needs Console, HttpClientOps, HttpClient {{
    print(Main.show(HttpClientOps.get_bytes("http://127.0.0.1:{port}/blob")))
    print(Main.show(HttpClientOps.post_bytes("http://127.0.0.1:{port}/echo", "application/octet-stream", BytesOps.from_text("héllo"))))
    match HttpClientOps.get("http://127.0.0.1:{port}/blob") {{
      Ok(t) => print("text:" + t),
      Err(e) => print("err:" + e),
    }}
  }}
}}
"#
    );
    let tests = r#"import main
import std.bytes
import std.webclient

test for Main {
  test "the double answers bytes with the octets of its text" {
    bind HttpClient to FixedHttpClient("https://x.test/a=hi")
    assert HttpClientOps.get_bytes("https://x.test/a") == Ok(BytesOps.from_text("hi"))
    assert HttpClientOps.post_bytes("https://x.test/a", "application/octet-stream", BytesOps.from_text("b")) == Ok(BytesOps.from_text("hi"))
    assert Main.show(HttpClientOps.get_bytes("https://x.test/none")) == "err:https://x.test/none: no answer is set for this url"
  }
}
"#;
    let dir = project("client", &[("main.nrv", &main), ("tests/main.nrvt", tests)]);
    let want = format!("ok:00ff108a\nok:68c3a96c6c6f\nerr:http://127.0.0.1:{port}/blob: stream did not contain valid UTF-8\n");
    assert_eq!(out(Command::new(BIN).arg("run").arg(&dir)), want);
    assert!(out(Command::new(BIN).arg("test").arg(&dir)).contains("1 passed, 0 failed"));
    assert_eq!(out(&mut Command::new(build(&dir))), want);
    let _ = std::fs::remove_dir_all(&dir);
}

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn http_get(port: u16) -> Vec<u8> {
    for _ in 0..100 {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) {
            write!(s, "GET /f HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut out = Vec::new();
            s.read_to_end(&mut out).unwrap();
            return out;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("server did not listen");
}

#[test]
fn reply_bytes_reaches_a_real_client_untouched() {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let main = format!(
        r#"import std.http
import std.bytes

class Main {{
  fn main() needs Http, HttpReply {{ http_serve({port}, Api.handle, 0) }}
}}

class Api {{
  fn handle(method: text, path: text, body: text) -> HttpResponse needs HttpReply {{
    match BytesOps.from_list([0, 255, 16, 138]) {{
      Ok(data) => HttpReply.bytes(status: 200, content_type: "application/octet-stream", disposition: "attachment", data: data),
      Err(e) => HttpResponse(status: 500, body: e),
    }}
  }}
}}
"#
    );
    let dir = project("reply", &[("main.nrv", &main)]);
    let _s = Server(Command::new(BIN).args(["run", dir.to_str().unwrap()]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
    let r = http_get(port);
    let at = r.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    assert_eq!(&r[at..], &[0, 255, 16, 138]);
    let head = String::from_utf8(r[..at].to_vec()).unwrap();
    assert!(head.contains("Content-Length: 4\r\n") && head.contains("Content-Type: application/octet-stream\r\n") && head.contains("Content-Disposition: attachment\r\n"), "{head}");
    let _ = std::fs::remove_dir_all(&dir);
}
