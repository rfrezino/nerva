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

fn mysql_versions() -> Vec<V> {
    let mut withdrawn = v("mysql", "1.3.0");
    withdrawn.withdrawn = true;
    vec![v("mysql", "1.0.0"), v("mysql", "1.2.0"), withdrawn, v("mysql", "2.0.0")]
}

#[test]
fn a_range_picks_the_highest_version_that_is_not_withdrawn() {
    let (url, _) = server(mysql_versions());
    let dir = project("range", "m = \"o.mysql@^1\"");
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(ok, "{err}");
    assert!(lock(&dir).contains("version = \"1.2.0\""), "{}", lock(&dir));
    assert_eq!(std::fs::read_to_string(dir.join(".nerva/deps/o.mysql@1.2.0/usecase/x.nrv")).unwrap(), "// mysql 1.2.0\n");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn transitive_requirements_are_resolved() {
    let mut app = v("app", "1.0.0");
    app.deps = vec!["o.mysql@>=1,<2"];
    let mut vs = mysql_versions();
    vs.push(app);
    let (url, _) = server(vs);
    let dir = project("trans", "a = \"o.app@1\"");
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(ok, "{err}");
    assert!(lock(&dir).contains("name = \"mysql\"") && dir.join(".nerva/deps/o.mysql@1.2.0/nerva.toml").exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_valid_lock_skips_resolution_and_update_resolves_again() {
    let (url, log) = server(mysql_versions());
    let dir = project("lock", "m = \"o.mysql@^1\"");
    assert!(fetch(&dir, &url, &[]).0);
    let first = lock(&dir);
    log.lock().unwrap().clear();
    assert!(fetch(&dir, &url, &[]).0);
    assert!(!log.lock().unwrap().iter().any(|p| p.ends_with("/packages/mysql")), "{:?}", log.lock().unwrap());
    assert_eq!(lock(&dir), first);
    assert!(fetch(&dir, &url, &["--update"]).0);
    assert!(log.lock().unwrap().iter().any(|p| p.ends_with("/packages/mysql")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_lock_that_no_longer_satisfies_the_manifest_is_resolved_again() {
    let (url, _) = server(mysql_versions());
    let dir = project("stale", "m = \"o.mysql@^1\"");
    assert!(fetch(&dir, &url, &[]).0);
    std::fs::write(dir.join("nerva.toml"), "[dependencies]\nm = \"o.mysql@^2\"\n").unwrap();
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(ok && err.contains("out of date"), "{err}");
    assert!(lock(&dir).contains("version = \"2.0.0\""));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_unsatisfiable_range_names_the_package() {
    let (url, _) = server(mysql_versions());
    let dir = project("unsat", "m = \"o.mysql@^5\"");
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(!ok && err.contains("no version of o.mysql satisfies `^5`"), "{err}");
    assert!(!dir.join(".nerva/deps").exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_archive_whose_files_differ_from_the_registry_checksum_is_refused() {
    let mut bad = v("mysql", "1.0.0");
    bad.archive_files = Some(vec![("usecase/x.nrv".into(), "// evil\n".into()), ("nerva.toml".into(), "x".into())]);
    let (url, _) = server(vec![bad]);
    let dir = project("tamper", "m = \"o.mysql@1\"");
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(!ok && err.contains("do not match"), "{err}");
    assert!(!dir.join(".nerva/deps").exists() && lock(&dir).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_changed_version_on_the_registry_fails_against_the_lock() {
    let (url, _) = server(mysql_versions());
    let dir = project("locksha", "m = \"o.mysql@^1\"");
    std::fs::write(dir.join("nerva.lock"), "[[package]]\nowner = \"o\"\nname = \"mysql\"\nversion = \"1.2.0\"\nsha256 = \"00\"\n").unwrap();
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(!ok && err.contains("changed on the registry"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_path_that_escapes_the_package_folder_is_refused() {
    let mut bad = v("mysql", "1.0.0");
    bad.raw_path = Some("mysql-1.0.0/../evil.nrv".into());
    let (url, _) = server(vec![bad]);
    let dir = project("escape", "m = \"o.mysql@1\"");
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(!ok && err.contains("unsafe file path"), "{err}");
    assert!(!dir.join(".nerva/deps").exists() && !dir.join(".nerva/evil.nrv").exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_package_that_needs_a_newer_nerva_than_the_pin_is_refused() {
    let mut m = v("mysql", "1.0.0");
    m.files = vec![("usecase/x.nrv".into(), "// m\n".into()), ("nerva.toml".into(), "[package]\nname = \"mysql\"\nversion = \"1.0.0\"\nnerva = \">=9\"\n".into())];
    let (url, _) = server(vec![m]);
    let dir = project("minnerva", "m = \"o.mysql@1\"");
    std::fs::write(dir.join("nerva.toml"), "[project]\nnerva = \"0.1.0\"\n\n[dependencies]\nm = \"o.mysql@1\"\n").unwrap();
    let (ok, err) = fetch(&dir, &url, &[]);
    assert!(!ok && err.contains("requires nerva >=9") && err.contains("pins nerva 0.1.0"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

mod common;

#[test]
fn a_dependency_can_name_its_registry_and_the_lock_remembers_it() {
    let (default_url, default_log) = server(vec![v("mysql", "1.0.0")]);
    let (other_url, other_log) = server(vec![v("redis", "2.0.0")]);
    let dir = project("named", "m = \"o.mysql@^1\"\nr = { ref = \"o.redis@^2\", registry = \"other\" }");
    let home = dir.join("home");
    let text = std::fs::read_to_string(dir.join("nerva.toml")).unwrap();
    std::fs::write(dir.join("nerva.toml"), format!("[registries]\nother = \"{other_url}\"\n{text}")).unwrap();
    let run = || std::process::Command::new(env!("CARGO_BIN_EXE_nerva")).arg("fetch").arg(&dir).arg(format!("--registry={default_url}")).env("NERVA_HOME", &home).env_remove("NERVA_TOKEN").output().unwrap();
    let out = run();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(default_log.lock().unwrap().iter().all(|p| p.contains("/mysql")), "{:?}", default_log.lock().unwrap());
    assert!(other_log.lock().unwrap().iter().all(|p| p.contains("/redis")) && !other_log.lock().unwrap().is_empty());
    let l = lock(&dir);
    assert!(l.contains(&format!("registry = \"{other_url}\"")) && l.contains(&format!("registry = \"{default_url}\"")), "{l}");
    // the lock still fits: a second fetch asks no one for versions, only for the archives
    let listings = |log: &Arc<Mutex<Vec<String>>>| log.lock().unwrap().iter().filter(|p| p.ends_with("/redis") || p.ends_with("/mysql")).count();
    let before = listings(&default_log) + listings(&other_log);
    assert!(run().status.success());
    assert_eq!(listings(&default_log) + listings(&other_log), before);
    std::fs::remove_dir_all(&dir).ok();
}
