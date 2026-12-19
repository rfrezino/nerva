//! `nerva new <dir> --from <owner.name>` against a canned in-process registry (std sockets, no network).
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HEADINGS: [&str; 8] = ["Context", "Decisions", "Layers", "Parts", "You own / the blueprint owns", "Extension points", "Operations", "Replacing a part"];
const MANIFEST: &str = "[project]\ntype = \"blueprint\"\n\n[package]\nname = \"site\"\nversion = \"0.1.0\"\nowner = \"acme\"\ndescription = \"A tiny site\"\n\n[blueprint]\nslots = [{ usecase = \"SitePages\", file = \"usecase/site_pages.nrv\" }]\nstarter = [\"usecase/site_pages.nrv\", \"tests/usecase/site_pages.nrvt\"]\n";
const LOCK: &str = "roots = [\"acme.pay@1.0.0\"]\n\n[[package]]\nowner = \"acme\"\nname = \"pay\"\nversion = \"1.0.0\"\nsha256 = \"abc\"\ndependencies = []\nregistry = \"http://127.0.0.1:9/api/v1\"\n";

fn nerva(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).env_remove("NERVA_TOKEN").env_remove("NERVA_REGISTRY").output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-newfrom-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// A blueprint project in a folder, ready for `nerva package`.
fn blueprint(name: &str, manifest: &str, lock: Option<&str>) -> PathBuf {
    let d = scratch(name);
    let arch: String = HEADINGS.iter().map(|h| format!("## {h}\ntext\n")).collect();
    let mut files = vec![
        ("nerva.toml", manifest.to_string()),
        ("ARCHITECTURE.md", arch),
        ("README.md", "A tiny site\n".into()),
        ("GUIDANCE.md", "Uses the built-in HTTP server. Write the SitePages usecase.\n".into()),
        ("host/serve.nrv", "import std.http\nimport usecase.site_pages\n\nhost Serve \"Serves the pages on the port in PORT\" {\n  fn run() needs Http, Env { http_serve(port: self.port(), handler: self.handle, limit: 0) }\n\n  private fn handle(_method: text, path: text, _body: text) -> HttpResponse {\n    match SitePages.run(path) {\n      Ok(page) => HttpResponse(status: 200, body: page),\n      Err(e) => HttpResponse(status: 404, body: e),\n    }\n  }\n\n  private fn port() -> integer needs Env {\n    match to_integer(env_or(name: \"PORT\", default: \"8080\")) {\n      Some(n) => n,\n      None => 8080,\n    }\n  }\n}\n".into()),
        ("usecase/site_pages.nrv", "usecase SitePages \"Renders the pages\" fills site.site_pages {\n  fn run(page: text) -> Result<text, text> { Ok(\"page \" + page) }\n}\n".into()),
        ("tests/usecase/site_pages.nrvt", "import usecase.site_pages\n\ntest for SitePages {\n  test \"serves a page\" {\n    assert SitePages.run(\"/\") == Ok(\"page /\")\n  }\n}\n".into()),
        ("composition/app.nrv", "import host.serve\n\ncomposition Site {\n  start Serve\n}\n".into()),
    ];
    if let Some(l) = lock {
        files.push(("nerva.lock", l.to_string()));
    }
    for (p, c) in files {
        let f = d.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, c).unwrap();
    }
    d
}

/// One served version: what `nerva package --body` would publish (files and archive).
struct Served {
    key: &'static str,
    version: String,
    files: Vec<(String, String)>,
    archive: Vec<u8>,
    blueprint: bool,
}

fn checksum(files: &[(String, String)]) -> String {
    let mut f = files.to_vec();
    f.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    hex::encode(Sha256::digest(f.iter().map(|(p, c)| format!("{p}\u{1}{c}")).collect::<Vec<_>>().join("\u{2}").as_bytes()))
}

/// Packages a project folder with the real `nerva package --body`; `explain --write` first for a blueprint.
fn served(key: &'static str, dir: &Path, write_usage: bool) -> Served {
    if write_usage {
        assert!(nerva(&["blueprint", "explain", "--write", dir.to_str().unwrap()]).status.success());
    }
    let o = nerva(&["package", dir.to_str().unwrap(), "--body"]);
    assert!(o.status.success(), "{}", err(&o));
    let body: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
    let files = body["files"].as_array().unwrap().iter().map(|f| (f["path"].as_str().unwrap().to_string(), f["content"].as_str().unwrap().to_string())).collect();
    Served { key, version: body["version"].as_str().unwrap().to_string(), files, archive: hex::decode(body["archive"].as_str().unwrap()).unwrap(), blueprint: write_usage }
}

fn respond(s: &mut std::net::TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(body);
}

/// Serves the packages of owner `acme`; returns the base URL.
fn server(vs: Vec<Served>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let path = String::from_utf8_lossy(&buf[..n]).split_whitespace().nth(1).unwrap_or("").to_string();
            // a blueprint is its own kind on the registry: served under /blueprints/, never under /packages/
            let (kind, tail) = match path.strip_prefix("/api/v1/accounts/acme/blueprints/") {
                Some(t) => (true, t),
                None => (false, path.strip_prefix("/api/v1/accounts/acme/packages/").unwrap_or("")),
            };
            let rest: Vec<&str> = tail.split('/').collect();
            let of = |name: &str| -> Vec<&Served> { vs.iter().filter(|x| x.blueprint == kind && x.key == format!("acme.{name}")).collect() };
            match rest[..] {
                [pkg] if !of(pkg).is_empty() => {
                    let info: Vec<_> = of(pkg).iter().map(|x| serde_json::json!({"version": x.version, "withdrawn": false})).collect();
                    respond(&mut s, "200 OK", "application/json", serde_json::json!({"version_info": info}).to_string().as_bytes());
                }
                [pkg, "versions", ver] | [pkg, "versions", ver, "archive"] => match of(pkg).into_iter().find(|x| x.version == ver) {
                    Some(x) if rest.len() == 3 => {
                        let body = serde_json::json!({"version": x.version, "withdrawn": false, "dependencies": [], "source_sha256": checksum(&x.files), "archive_sha256": hex::encode(Sha256::digest(&x.archive))});
                        respond(&mut s, "200 OK", "application/json", body.to_string().as_bytes());
                    }
                    Some(x) => respond(&mut s, "200 OK", "application/gzip", &x.archive),
                    None => respond(&mut s, "404 Not Found", "application/json", b"{\"error\":\"no such version\"}"),
                },
                _ => respond(&mut s, "404 Not Found", "application/json", b"{\"error\":\"not found\"}"),
            }
        }
    });
    url
}

#[test]
fn scaffolds_an_app_that_must_fill_its_slots() {
    // a blueprint that pins the toolchain passes the pin on
    let pin = out(&nerva(&["--version"])).trim().trim_start_matches("nerva ").to_string();
    let url = server(vec![served("acme.site", &blueprint("src1", &MANIFEST.replace("type = \"blueprint\"\n", &format!("type = \"blueprint\"\nnerva = \"{pin}\"\n")), None), true)]);
    let app = scratch("app1");
    let a = app.to_str().unwrap();
    // `--from <ref>` may come before the path, and a bare owner.name takes the highest version
    let o = nerva(&["new", "--from", "acme.site", a, &format!("--registry={url}")]);
    assert!(o.status.success(), "{}", err(&o));
    let text = out(&o);
    for want in ["created", "from acme.site@0.1.0", "slots to write", "site.site_pages (usecase SitePages) in usecase/site_pages.nrv", "run(page: text) -> Result<text, text>", "are not copied", "next: nerva check"] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    for kept in ["host/serve.nrv", "composition/main.nrv", "domain", "usecase"] {
        assert!(app.join(kept).exists(), "{kept}");
    }
    assert!(std::fs::read_to_string(app.join("ARCHITECTURE.md")).unwrap().contains("<!-- nerva:blueprint site begin -->") && !app.join("BLUEPRINT.json").exists() && !app.join("GUIDANCE.md").exists() && !app.join("README.md").exists(), "the blueprint keeps its own documents; the app gets its guidance in ARCHITECTURE.md");
    assert!(!app.join("usecase/site_pages.nrv").exists(), "a starter file is not copied");
    let manifest = std::fs::read_to_string(app.join("nerva.toml")).unwrap();
    for want in ["type = \"app\"", "[blueprints]", "site = \"acme.site@0.1.0\"", &format!("nerva = \"{pin}\"") ] {
        assert!(manifest.contains(want), "{want}\n{manifest}");
    }
    assert!(!manifest.contains("[package]") && !manifest.contains("starter") && !manifest.contains("slots"), "the slots are the blueprint's, not the app's: {manifest}");
    let lock = std::fs::read_to_string(app.join("nerva.lock")).unwrap();
    assert!(lock.contains("[[blueprint]]") && lock.contains("name = \"site\"") && lock.contains("id = \"acme.site@0.1.0\"") && lock.contains("sha256 = "), "{lock}");
    assert!(app.join(".nerva/blueprints/site/BLUEPRINT.json").is_file());
    // the new project fails with E0622 until the slot is written, then checks and tests
    let o = nerva(&["check", "--read-only", a]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("E0622") && err(&o).contains("SitePages"), "{}", err(&o));
    std::fs::write(app.join("usecase/site_pages.nrv"), "usecase SitePages \"Renders my pages\" fills site.site_pages {\n  fn run(page: text) -> Result<text, text> { Ok(\"mine \" + page) }\n}\n").unwrap();
    std::fs::create_dir_all(app.join("tests/usecase")).unwrap();
    std::fs::write(app.join("tests/usecase/site_pages.nrvt"), "import usecase.site_pages\n\ntest for SitePages {\n  test \"serves a page\" {\n    assert SitePages.run(\"/x\") == Ok(\"mine /x\")\n  }\n}\n").unwrap();
    let o = nerva(&["check", "--read-only", a]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let o = nerva(&["test", a]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
}

#[test]
fn the_blueprint_copy_is_restored_by_fetch_and_a_changed_one_is_refused() {
    let url = server(vec![served("acme.site", &blueprint("src-restore", MANIFEST, None), true)]);
    let app = scratch("app-restore");
    let a = app.to_str().unwrap();
    let reg = format!("--registry={url}");
    assert!(nerva(&["new", "--from", "acme.site", a, &reg]).status.success());
    let copy = app.join(".nerva/blueprints/site/BLUEPRINT.json");
    let good = std::fs::read_to_string(&copy).unwrap();
    let check = || {
        let o = nerva(&["check", "--read-only", a]);
        (o.status.code(), err(&o))
    };
    // a fresh clone has no .nerva: E0628 until `nerva fetch` brings the blueprint back, verified against the lock
    std::fs::remove_dir_all(app.join(".nerva")).unwrap();
    let (code, e) = check();
    assert!(code == Some(1) && e.contains("E0628") && e.contains("nerva fetch"), "{e}");
    let f = nerva(&["fetch", a, &reg]);
    assert!(f.status.success(), "{}{}", out(&f), err(&f));
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), good, "the restored copy is the published one");
    assert!(check().1.contains("E0622"), "the slots are known again");
    // a copy edited by hand does not match the lock; fetch puts the published one back
    std::fs::write(&copy, "{\"slots\": []}").unwrap();
    assert!(check().1.contains("does not match nerva.lock"));
    assert!(nerva(&["fetch", a, &reg]).status.success());
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), good);
    // a lock whose checksum the registry's blueprint does not satisfy is refused, not trusted
    let lock = std::fs::read_to_string(app.join("nerva.lock")).unwrap();
    let sha = lock.lines().find_map(|l| l.strip_prefix("sha256 = \"")).unwrap().trim_end_matches('"').to_string();
    std::fs::write(app.join("nerva.lock"), lock.replace(&sha, &"0".repeat(64))).unwrap();
    std::fs::remove_dir_all(app.join(".nerva")).unwrap();
    let f = nerva(&["fetch", a, &reg]);
    assert_eq!(f.status.code(), Some(1));
    assert!(err(&f).contains("differs from the checksum in nerva.lock"), "{}", err(&f));
    assert!(!copy.exists(), "nothing untrusted is kept");
}

#[test]
fn copies_the_parts_and_fetches_them() {
    let pay_files = vec![("infra/pay.nrv".to_string(), "// pay\n".to_string()), ("nerva.toml".to_string(), "x".to_string())];
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(vec![], flate2::Compression::default()));
    for (p, c) in &pay_files {
        let mut h = tar::Header::new_gnu();
        h.set_size(c.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(&mut h, format!("pay-1.0.0/{p}"), c.as_bytes()).unwrap();
    }
    let pay = Served { key: "acme.pay", version: "1.0.0".into(), files: pay_files, archive: tar.into_inner().unwrap().finish().unwrap(), blueprint: false };
    let manifest = format!("{MANIFEST}\n[dependencies]\npay = \"acme.pay@^1\"\n");
    let url = server(vec![served("acme.site", &blueprint("src2", &manifest, Some(LOCK)), true), pay]);
    let app = scratch("app2");
    let o = nerva(&["new", app.to_str().unwrap(), "--from=acme.site@^0.1", &format!("--registry={url}")]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let m = std::fs::read_to_string(app.join("nerva.toml")).unwrap();
    assert!(m.contains("[dependencies]") && m.contains("pay = \"acme.pay@^1\""), "{m}");
    assert!(std::fs::read_to_string(app.join("nerva.lock")).unwrap().contains("acme") && app.join(".nerva/deps/acme.pay@1.0.0/infra/pay.nrv").exists());
}

#[test]
fn refuses_what_is_not_a_blueprint_or_cannot_be_used() {
    let pkg = scratch("plain");
    std::fs::create_dir_all(pkg.join("infra")).unwrap();
    std::fs::write(pkg.join("nerva.toml"), "[project]\ntype = \"package\"\n\n[package]\nname = \"plain\"\nversion = \"1.0.0\"\nowner = \"acme\"\n").unwrap();
    std::fs::write(pkg.join("infra/x.nrv"), "type Cents = integer\n").unwrap();
    let url = server(vec![served("acme.plain", &pkg, false), served("acme.site", &blueprint("src3", MANIFEST, None), true)]);
    let reg = format!("--registry={url}");
    let app = scratch("app3");
    let a = app.to_str().unwrap();
    let o = nerva(&["new", a, "--from", "acme.plain", &reg]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("answered 404") && !app.exists(), "{}", err(&o));
    let o = nerva(&["new", a, "--from", "acme.site@^9", &reg]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("no version of acme.site") && err(&o).contains("0.1.0"), "{}", err(&o));
    assert_eq!(nerva(&["new", a, "--from", "acme.site", "--service", &reg]).status.code(), Some(2));
    assert_eq!(nerva(&["new", a, "--from", "nonsense", &reg]).status.code(), Some(2));
    assert_eq!(nerva(&["new", a, "--from"]).status.code(), Some(2));
    std::fs::create_dir_all(&app).unwrap();
    let o = nerva(&["new", a, "--from", "acme.site", &reg]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("already exists"));
}

#[test]
fn starts_from_a_blueprint_in_a_folder() {
    let src = blueprint("src5", MANIFEST, None);
    let s = src.to_str().unwrap();
    assert!(nerva(&["blueprint", "explain", "--write", s]).status.success());
    let app = scratch("app5");
    let o = nerva(&["new", app.to_str().unwrap(), "--from", s]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(std::fs::read_to_string(app.join("nerva.toml")).unwrap().contains("site = \"acme.site@0.1.0\""));
    // the folder is pinned by checksum: a change is E0628 until `nerva fetch` accepts it
    let a = app.to_str().unwrap();
    assert!(!out(&nerva(&["check", a, "--read-only"])).contains("E0628"));
    let json = src.join("BLUEPRINT.json");
    let text = std::fs::read_to_string(&json).unwrap();
    std::fs::write(&json, format!("{text}\n")).unwrap();
    let o = nerva(&["check", a, "--read-only"]);
    assert!(format!("{}{}", out(&o), err(&o)).contains("E0628"), "{}{}", out(&o), err(&o));
    assert!(nerva(&["fetch", a]).status.success());
    assert!(!out(&nerva(&["check", a, "--read-only"])).contains("E0628"));
    // a folder that is not a blueprint is refused
    let pkg = scratch("plain5");
    std::fs::create_dir_all(pkg.join("infra")).unwrap();
    std::fs::write(pkg.join("nerva.toml"), "[project]\ntype = \"package\"\n\n[package]\nname = \"plain\"\nversion = \"1.0.0\"\n").unwrap();
    std::fs::write(pkg.join("infra/x.nrv"), "type Cents = integer\n").unwrap();
    let o = nerva(&["new", scratch("app6").to_str().unwrap(), "--from", pkg.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("is not a blueprint"), "{}", err(&o));
}

#[test]
fn a_bare_slot_id_is_e0626_and_a_key_that_is_not_the_package_name_is_e0628() {
    let src = blueprint("src7", MANIFEST, None);
    assert!(nerva(&["blueprint", "explain", "--write", src.to_str().unwrap()]).status.success());
    let app = scratch("app7");
    let a = app.to_str().unwrap();
    assert!(nerva(&["new", a, "--from", src.to_str().unwrap()]).status.success());
    std::fs::write(app.join("usecase/site_pages.nrv"), "usecase SitePages \"Renders my pages\" fills site_pages {\n  fn run(page: text) -> Result<text, text> { Ok(\"mine \" + page) }\n}\n").unwrap();
    let e = err(&nerva(&["check", "--read-only", a]));
    assert!(e.contains("E0626") && e.contains("site.site_pages"), "{e}");
    let m = std::fs::read_to_string(app.join("nerva.toml")).unwrap();
    std::fs::write(app.join("nerva.toml"), m.replace("[blueprints]\nsite =", "[blueprints]\nother =")).unwrap();
    let l = std::fs::read_to_string(app.join("nerva.lock")).unwrap();
    std::fs::write(app.join("nerva.lock"), l.replace("name = \"site\"", "name = \"other\"")).unwrap();
    let e = err(&nerva(&["check", "--read-only", a]));
    assert!(e.contains("E0628") && e.contains("other"), "{e}");
}

#[test]
fn two_blueprint_locks_survive_fetch() {
    let src = blueprint("src8", MANIFEST, None);
    assert!(nerva(&["blueprint", "explain", "--write", src.to_str().unwrap()]).status.success());
    let app = scratch("app8");
    let a = app.to_str().unwrap();
    assert!(nerva(&["new", a, "--from", src.to_str().unwrap()]).status.success());
    let lock = std::fs::read_to_string(app.join("nerva.lock")).unwrap();
    let block = lock.split("[[blueprint]]").nth(1).unwrap().to_string();
    let second = format!("{lock}\n[[blueprint]]\n{}", block.replace("name = \"site\"", "name = \"two\"").trim_start());
    std::fs::write(app.join("nerva.lock"), &second).unwrap();
    assert!(nerva(&["fetch", a]).status.success());
    let after = std::fs::read_to_string(app.join("nerva.lock")).unwrap();
    assert_eq!(after.matches("[[blueprint]]").count(), 2, "{after}");
    assert!(after.contains("name = \"two\"") && after.contains(block.trim()), "{after}");
}
