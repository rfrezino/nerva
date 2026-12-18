//! Named registries and stored API keys: `nerva registry`, `login`, `logout`, `publish` (RFC-052).
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

fn nerva(home: &std::path::Path, cwd: &std::path::Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_nerva"))
        .args(args)
        .current_dir(cwd)
        .env("NERVA_HOME", home)
        .env_remove("NERVA_TOKEN")
        .env_remove("NERVA_REGISTRY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

/// Answers `{"email":"k@x.io"}` to everything and logs each request's first line and Authorization header.
fn server() -> (String, Arc<Mutex<Vec<String>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let log = Arc::new(Mutex::new(vec![]));
    let l2 = log.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            // the whole request, body included: replying and closing while the client still uploads resets the connection
            let mut data = vec![];
            let mut buf = [0u8; 65536];
            let head_end = loop {
                let n = s.read(&mut buf).unwrap_or(0);
                data.extend_from_slice(&buf[..n]);
                if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i + 4;
                }
                if n == 0 {
                    break data.len();
                }
            };
            let head = String::from_utf8_lossy(&data[..head_end]).to_string();
            let length: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
            while data.len() < head_end + length {
                let n = s.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n]);
            }
            let req = head;
            let first = req.lines().next().unwrap_or("").to_string();
            let auth = req.lines().find(|l| l.to_lowercase().starts_with("authorization:")).unwrap_or("").to_string();
            l2.lock().unwrap().push(format!("{first} | {auth}"));
            let body = r#"{"email":"k@x.io"}"#;
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    (url, log)
}

#[test]
fn registries_login_and_publish() {
    let dir = std::env::temp_dir().join(format!("nerva-regcfg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (home, proj) = (dir.join("home"), dir.join("proj"));
    std::fs::create_dir_all(&proj).unwrap();
    let (url, log) = server();

    let (code, _, err) = nerva(&home, &proj, &["registry", "add", "acme", "ftp://x"], "");
    assert_eq!(code, 1, "{err}");
    assert_eq!(nerva(&home, &proj, &["registry", "add", "acme", &url], "").0, 0);
    assert_eq!(nerva(&home, &proj, &["registry", "default", "acme"], "").0, 0);
    assert!(nerva(&home, &proj, &["registry", "list"], "").1.contains("(default)"));

    // a project entry wins over the global one of the same name and is listed too
    std::fs::write(proj.join("nerva.toml"), "[registries]\nmine = \"http://127.0.0.1:1\"\n").unwrap();
    let listed = nerva(&home, &proj, &["registry", "list"], "").1;
    assert!(listed.contains("mine") && listed.contains("acme"), "{listed}");

    // login verifies the key with the registry, then stores it privately
    let (code, out, err) = nerva(&home, &proj, &["login"], "secret-key\n");
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("logged in to acme as k@x.io"), "{out}");
    assert!(log.lock().unwrap().iter().any(|l| l.contains("GET /api/v1/me") && l.contains("Bearer secret-key")));
    let creds = home.join("credentials.toml");
    assert!(std::fs::read_to_string(&creds).unwrap().contains("secret-key"));
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&creds).unwrap().permissions()) & 0o777, 0o600);
    assert!(nerva(&home, &proj, &["registry", "list"], "").1.contains("(logged in)"));

    // publish sends the stored key to the default registry
    std::fs::write(proj.join("nerva.toml"), "[project]\ntype = \"contract\"\n\n[package]\nname = \"p\"\nversion = \"0.1.0\"\nowner = \"o\"\n").unwrap();
    std::fs::create_dir_all(proj.join("domain")).unwrap();
    std::fs::write(proj.join("domain/p.nrv"), "contract Pp {\n    fn one(a: text) -> text\n}\n").unwrap();
    let (code, out, err) = nerva(&home, &proj, &["publish", proj.to_str().unwrap()], "");
    assert_eq!(code, 0, "{out}{err}");
    assert!(log.lock().unwrap().iter().any(|l| l.contains("POST /api/v1/accounts/o/contracts/p/versions") && l.contains("Bearer secret-key")), "{:?}", log.lock().unwrap());

    // after logout, publish refuses and says what to do
    assert_eq!(nerva(&home, &proj, &["logout"], "").0, 0);
    let (code, _, err) = nerva(&home, &proj, &["publish", proj.to_str().unwrap()], "");
    assert_eq!(code, 1);
    assert!(err.contains("nerva login"), "{err}");

    // an unknown registry name is refused with the fix
    let (code, _, err) = nerva(&home, &proj, &["publish", proj.to_str().unwrap(), "--registry=nope"], "");
    assert_eq!(code, 1);
    assert!(err.contains("nerva registry add"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
