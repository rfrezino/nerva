//! `nerva fetch` against a canned in-process registry (std sockets, no network).
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct V {
    pkg: &'static str,
    version: &'static str,
    withdrawn: bool,
    deps: Vec<&'static str>,
    /// what the registry claims the files are (its source_sha256)
    files: Vec<(String, String)>,
    /// what the archive really holds, when it differs
    archive_files: Option<Vec<(String, String)>>,
    /// a raw tar path replacing the first file's, to try path escapes
    raw_path: Option<String>,
}

fn v(pkg: &'static str, version: &'static str) -> V {
    V { pkg, version, withdrawn: false, deps: vec![], files: vec![("usecase/x.nrv".into(), format!("// {pkg} {version}\n")), ("nerva.toml".into(), "x".into())], archive_files: None, raw_path: None }
}

fn checksum(files: &[(String, String)]) -> String {
    let mut f = files.to_vec();
    f.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    hex::encode(Sha256::digest(f.iter().map(|(p, c)| format!("{p}\u{1}{c}")).collect::<Vec<_>>().join("\u{2}").as_bytes()))
}

fn archive(v: &V) -> Vec<u8> {
    let files = v.archive_files.clone().unwrap_or_else(|| v.files.clone());
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(vec![], flate2::Compression::default()));
    for (i, (p, c)) in files.iter().enumerate() {
        let mut h = tar::Header::new_gnu();
        h.set_size(c.len() as u64);
        h.set_mode(0o644);
        let name = match (&v.raw_path, i) {
            (Some(r), 0) => r.clone(),
            _ => format!("{}-{}/{p}", v.pkg, v.version),
        };
        h.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes()); // set_path would refuse `..`
        h.set_cksum();
        tar.append(&h, c.as_bytes()).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

fn respond(s: &mut std::net::TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(body);
}

/// Serves the versions as owner `o`; returns the base URL and the log of requested paths.
fn server(vs: Vec<V>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(vec![]));
    let l2 = log.clone();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let path = String::from_utf8_lossy(&buf[..n]).split_whitespace().nth(1).unwrap_or("").to_string();
            l2.lock().unwrap().push(path.clone());
            let rest: Vec<&str> = path.strip_prefix("/api/v1/accounts/o/packages/").unwrap_or("").split('/').collect();
            let of = |pkg: &str| -> Vec<&V> { vs.iter().filter(|x| x.pkg == pkg).collect() };
            match rest[..] {
                [pkg] if !of(pkg).is_empty() => {
                    let info: Vec<_> = of(pkg).iter().map(|x| serde_json::json!({"version": x.version, "withdrawn": x.withdrawn})).collect();
                    respond(&mut s, "200 OK", "application/json", serde_json::json!({"version_info": info}).to_string().as_bytes());
                }
                [pkg, "versions", ver] | [pkg, "versions", ver, "archive"] => match of(pkg).into_iter().find(|x| x.version == ver) {
                    Some(x) if rest.len() == 3 => {
                        let deps: Vec<String> = x.deps.iter().map(|d| d.to_string()).collect();
                        let body = serde_json::json!({"version": x.version, "withdrawn": x.withdrawn, "dependencies": deps, "source_sha256": checksum(&x.files), "archive_sha256": hex::encode(Sha256::digest(archive(x)))});
                        respond(&mut s, "200 OK", "application/json", body.to_string().as_bytes());
                    }
                    Some(x) => respond(&mut s, "200 OK", "application/gzip", &archive(x)),
                    None => respond(&mut s, "404 Not Found", "application/json", b"{\"error\":\"no such version\"}"),
                },
                _ => respond(&mut s, "404 Not Found", "application/json", b"{\"error\":\"not found\"}"),
            }
        }
    });
    (url, log)
}

fn project(name: &str, deps: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-fetch-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("nerva.toml"), format!("[dependencies]\n{deps}\n")).unwrap();
    dir
}

fn fetch(dir: &PathBuf, url: &str, extra: &[&str]) -> (bool, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_nerva")).arg("fetch").arg(dir).arg(format!("--registry={url}")).args(extra).env_remove("NERVA_TOKEN").output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn lock(dir: &PathBuf) -> String {
    std::fs::read_to_string(dir.join("nerva.lock")).unwrap_or_default()
}


fn versions() -> Vec<V> {
    let mut y = v("y", "1.0.0");
    y.deps = vec!["o.x@^0.2"];
    let mut y2 = v("y", "1.1.0");
    y2.deps = vec!["o.x@^0.5"];
    vec![v("x", "0.2.0"), v("x", "0.2.4"), v("x", "0.5.0"), v("x", "0.5.3"), y, y2]
}

fn deps(dir: &PathBuf) -> Vec<String> {
    let mut d: Vec<String> = std::fs::read_dir(dir.join(".nerva/deps")).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    d.sort();
    d
}

#[test]
fn two_versions_of_one_package_coexist() {
    let (url, _) = server(versions());
    let dir = project("diamond", "a = \"o.x@^0.5\"\ny = \"o.y@1.0.0\"");
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(ok, "{err}");
    assert_eq!(deps(&dir), ["o.x@0.2.4", "o.x@0.5.3", "o.y@1.0.0"]);
    let l = lock(&dir);
    assert!(l.contains("roots = [\"o.x@0.5.3\", \"o.y@1.0.0\"]") && l.contains("dependencies = [\"o.x@0.2.4\"]"), "{l}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn one_package_under_two_root_keys() {
    let (url, _) = server(versions());
    let dir = project("twokeys", "x_new = \"o.x@^0.5\"\nx_old = \"o.x@^0.2\"");
    assert!(fetch(&dir, &url, &[]).0);
    assert_eq!(deps(&dir), ["o.x@0.2.4", "o.x@0.5.3"]);
    assert!(lock(&dir).contains("roots = [\"o.x@0.5.3\", \"o.x@0.2.4\"]"), "{}", lock(&dir));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_existing_instance_is_reused_when_it_satisfies() {
    let (url, _) = server(versions());
    let dir = project("reuse", "a = \"o.x@0.5.0\"\ny = \"o.y@1.1\"");
    assert!(fetch(&dir, &url, &[]).0);
    // y 1.1 asks ^0.5, the root's 0.5.0 satisfies it: no 0.5.3 instance
    assert_eq!(deps(&dir), ["o.x@0.5.0", "o.y@1.1.0"]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn second_fetch_is_a_no_op_and_an_old_lock_is_resolved_again() {
    let (url, log) = server(versions());
    let dir = project("noop", "a = \"o.x@^0.5\"\ny = \"o.y@1.0.0\"");
    assert!(fetch(&dir, &url, &[]).0);
    let first = lock(&dir);
    log.lock().unwrap().clear();
    assert!(fetch(&dir, &url, &[]).0);
    assert!(!log.lock().unwrap().iter().any(|p| p.ends_with("/packages/x")));
    assert_eq!(lock(&dir), first);
    // old format (no roots, no dependencies): resolved again, but a recorded sha256 is still checked
    std::fs::write(dir.join("nerva.lock"), "[[package]]\nowner = \"o\"\nname = \"x\"\nversion = \"0.5.3\"\nsha256 = \"00\"\n").unwrap();
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(!ok && err.contains("changed on the registry"), "{err}");
    std::fs::write(dir.join("nerva.lock"), "[[package]]\nowner = \"o\"\nname = \"z\"\nversion = \"0.5.3\"\nsha256 = \"00\"\n").unwrap();
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(ok && err.contains("out of date") && lock(&dir).contains("roots"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn stale_folders_go_and_toolchain_entries_stay() {
    let (url, _) = server(versions());
    let dir = project("stale", "a = \"o.x@^0.5\"");
    std::fs::create_dir_all(dir.join(".nerva/deps/o.x")).unwrap();
    std::fs::create_dir_all(dir.join(".nerva/deps/o.x@0.1.0")).unwrap();
    std::fs::write(dir.join("nerva.lock"), "[[toolchain]]\nversion = \"1.0.0\"\ntarget = \"t\"\nsha256 = \"ab\"\n").unwrap();
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(ok, "{err}");
    assert_eq!(deps(&dir), ["o.x@0.5.3"]);
    assert!(lock(&dir).contains("[[toolchain]]\nversion = \"1.0.0\""), "{}", lock(&dir));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_unsatisfiable_entry_still_errors() {
    let (url, _) = server(versions());
    let dir = project("unsat", "a = \"o.x@0.9\"");
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(!ok && err.contains("no version of o.x satisfies `0.9`") && err.contains("asked by nerva.toml"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

mod common;
