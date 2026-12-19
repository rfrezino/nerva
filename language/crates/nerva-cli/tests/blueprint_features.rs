//! Features and plugin points (RFC-053), end to end against a canned in-process registry (std sockets, no network):
//! the real `examples/website_blueprint` and the demo parts it uses are packaged with `nerva package --body` and served.
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn nerva(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).env_remove("NERVA_TOKEN").env_remove("NERVA_REGISTRY").output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn scratch(name: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("nerva-features-{name}-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    d
}

struct Served {
    key: String,
    version: String,
    dependencies: Vec<String>,
    files: Vec<(String, String)>,
    archive: Vec<u8>,
}

fn checksum(files: &[(String, String)]) -> String {
    let mut f = files.to_vec();
    f.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    hex::encode(Sha256::digest(f.iter().map(|(p, c)| format!("{p}\u{1}{c}")).collect::<Vec<_>>().join("\u{2}").as_bytes()))
}

/// What `nerva package --body` would publish for a project folder of the repository.
fn served(dir: &Path) -> Served {
    let o = nerva(&["package", dir.to_str().unwrap(), "--body"]);
    assert!(o.status.success(), "{}", err(&o));
    let body: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
    let files = body["files"].as_array().unwrap().iter().map(|f| (f["path"].as_str().unwrap().to_string(), f["content"].as_str().unwrap().to_string())).collect();
    let manifest: toml::Table = std::fs::read_to_string(dir.join("nerva.toml")).unwrap().parse().unwrap();
    let pkg = &manifest["package"];
    Served { key: format!("{}.{}", pkg["owner"].as_str().unwrap(), pkg["name"].as_str().unwrap()), version: body["version"].as_str().unwrap().to_string(), dependencies: body["dependencies"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect(), files, archive: hex::decode(body["archive"].as_str().unwrap()).unwrap() }
}

fn respond(s: &mut std::net::TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(body);
}

fn server(vs: Vec<Served>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let path = String::from_utf8_lossy(&buf[..n]).split_whitespace().nth(1).unwrap_or("").to_string();
            let tail = path.strip_prefix("/api/v1/accounts/").unwrap_or("");
            let rest: Vec<&str> = tail.split('/').collect();
            let of = |owner: &str, name: &str| -> Vec<&Served> { vs.iter().filter(|x| x.key == format!("{owner}.{name}")).collect() };
            match rest[..] {
                [owner, _, pkg] if !of(owner, pkg).is_empty() => {
                    let info: Vec<_> = of(owner, pkg).iter().map(|x| serde_json::json!({"version": x.version, "withdrawn": false})).collect();
                    respond(&mut s, "200 OK", "application/json", serde_json::json!({"version_info": info}).to_string().as_bytes());
                }
                [owner, _, pkg, "versions", ver] | [owner, _, pkg, "versions", ver, "archive"] => match of(owner, pkg).into_iter().find(|x| x.version == ver) {
                    Some(x) if rest.len() == 5 => {
                        let body = serde_json::json!({"version": x.version, "withdrawn": false, "dependencies": x.dependencies, "source_sha256": checksum(&x.files), "archive_sha256": hex::encode(Sha256::digest(&x.archive))});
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

fn copy_example(name: &str) -> PathBuf {
    let d = scratch(name);
    let o = Command::new("cp").args(["-R", repo("examples/website_blueprint").to_str().unwrap(), d.to_str().unwrap()]).output().unwrap();
    assert!(o.status.success());
    d
}

/// The demo parts and the example blueprint. The parts are packaged from a scratch copy (a package needs its own dependency fetched to check).
fn registry() -> String {
    let greeting = || served(&repo("language/crates/nerva-cli/tests/fixtures/registry_demo/greeting"));
    let polite = scratch("polite");
    let o = Command::new("cp").args(["-R", repo("language/crates/nerva-cli/tests/fixtures/registry_demo/polite_greeting").to_str().unwrap(), polite.to_str().unwrap()]).output().unwrap();
    assert!(o.status.success());
    let o = nerva(&["fetch", polite.to_str().unwrap(), &format!("--registry={}", server(vec![greeting()]))]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    server(vec![greeting(), served(&polite), served(&repo("examples/website_blueprint"))])
}

const USECASE: &str = "import domain.auth_provider\n\nusecase SitePages \"Renders my pages\" fills site.site_pages {\n  fn run(page: text, provider: ProviderName, token: Token) -> Result<text, text> {\n    Ok(\"mine \" + page)\n  }\n}\n";
const USECASE_TEST: &str = "import usecase.site_pages\nimport domain.auth_provider\n\ntest for SitePages {\n  test \"serves a page\" {\n    assert SitePages.run(page: \"x\", provider: ProviderName(\"\"), token: Token(\"\")) == Ok(\"mine x\")\n  }\n}\n";

fn fill_slot(app: &Path) {
    std::fs::write(app.join("usecase/site_pages.nrv"), USECASE).unwrap();
    std::fs::create_dir_all(app.join("tests/usecase")).unwrap();
    std::fs::write(app.join("tests/usecase/site_pages.nrvt"), USECASE_TEST).unwrap();
}

fn read(app: &Path, f: &str) -> String {
    std::fs::read_to_string(app.join(f)).unwrap_or_else(|_| panic!("{f} is missing in {}", app.display()))
}

#[test]
fn the_example_describes_its_features_and_plugin_points() {
    let o = nerva(&["blueprint", "explain", repo("examples/website_blueprint").to_str().unwrap(), "--format=json"]);
    assert!(o.status.success(), "{}", err(&o));
    let doc: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
    let r = &doc["result"];
    let names: Vec<&str> = r["features"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["audit_log", "google_auth"]);
    let google = &r["features"][1];
    assert_eq!(google["default"], true);
    assert_eq!(google["adds"]["plugs"][0], "auth=GoogleAuth");
    assert_eq!(r["features"][0]["adds"]["otherwise"][0], "AuditLog=NullAuditLog");
    let auth = &r["plugin_points"][0];
    assert_eq!(auth["contract"], "AuthProvider");
    assert_eq!(auth["default"][0], "GoogleAuth");
    assert_eq!(auth["add_command"], "nerva blueprint plugin add site.auth <Class>");
    assert!(auth["operations"][1]["signature"].as_str().unwrap().starts_with("verify(token: Token)"));
}

#[test]
fn a_bad_features_table_is_refused_with_the_reason() {
    let d = copy_example("badfeat");
    let manifest = read(&d, "nerva.toml");
    let try_manifest = |m: &str| {
        std::fs::write(d.join("nerva.toml"), m).unwrap();
        err(&nerva(&["blueprint", "explain", d.to_str().unwrap()]))
    };
    assert!(try_manifest(&manifest.replace("default = true,", "default = true, colour = \"red\",")).contains("unknown key `colour`"));
    assert!(try_manifest(&manifest.replace("conformance = ", "tests = 1, conformance = ")).contains("unknown key `tests`"));
    assert!(try_manifest(&manifest.replace("files = [\"infra/google_auth.nrv\"]", "files = [\"infra/missing.nrv\"]")).contains("file `infra/missing.nrv` does not exist"));
    assert!(try_manifest(&manifest.replace("binds = [\"AuditLog=ConsoleAuditLog\"]", "binds = [\"AuditLog=Nope\"]")).contains("is not a `bind` line of composition/"));
    assert!(try_manifest(&manifest.replace("\"AuditLog=NullAuditLog\"", "\"AuditLog=NoSuchFile\"")).contains("`otherwise` entry"));
    assert!(try_manifest(&manifest).is_empty(), "the untouched example explains cleanly");
}

#[test]
fn a_stale_dispatcher_stops_package_and_explain_write_fixes_it() {
    let d = copy_example("stale");
    let dispatcher = d.join("infra/auth_provider_dispatch.nrv");
    // still valid, but not what the code says
    std::fs::write(&dispatcher, read(&d, "infra/auth_provider_dispatch.nrv").replace("do not edit", "edit freely")).unwrap();
    let o = nerva(&["package", d.to_str().unwrap(), "--body"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("infra/auth_provider_dispatch.nrv is out of date"), "{}", err(&o));
    let o = nerva(&["blueprint", "explain", d.to_str().unwrap(), "--write"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(read(&d, "infra/auth_provider_dispatch.nrv").contains("GoogleAuth.verify(token)"));
    assert!(nerva(&["package", d.to_str().unwrap(), "--body"]).status.success());
}

#[test]
fn defaults_without_and_with_choose_files_binds_and_plugins() {
    let url = registry();
    let reg = format!("--registry={url}");
    // default set: google_auth on, audit_log off (the null log is bound)
    let a = scratch("defaults");
    let o = nerva(&["new", a.to_str().unwrap(), "--from", "local.site", &reg]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("features: audit_log (off), google_auth (on)") && out(&o).contains("plugin point site.auth (AuthProvider): GoogleAuth"), "{}", out(&o));
    assert!(a.join("infra/google_auth.nrv").exists() && a.join("tests/infra/google_auth.nrvt").exists());
    assert!(!a.join("infra/console_audit_log.nrv").exists() && a.join("infra/null_audit_log.nrv").exists());
    let comp = read(&a, "composition/main.nrv");
    assert!(comp.contains("bind AuditLog to NullAuditLog") && !comp.contains("ConsoleAuditLog") && comp.contains("import infra.null_audit_log"), "{comp}");
    let m = read(&a, "nerva.toml");
    assert!(m.contains("[features]\nsite = [\"google_auth\"]") && m.contains("[plugins.site]\nauth = [\"GoogleAuth\"]") && !m.contains("[blueprint.plugins"), "the plugin points are the blueprint's, not the app's: {m}");
    // E0622 until the app writes its usecase, then the new project checks, tests and passes the plugin's conformance test
    let o = nerva(&["check", "--read-only", a.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("E0622"), "{}", err(&o));
    fill_slot(&a);
    let o = nerva(&["check", "--read-only", a.to_str().unwrap()]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let o = nerva(&["test", a.to_str().unwrap()]);
    assert!(o.status.success() && out(&o).contains("GoogleAuth names itself"), "{}{}", out(&o), err(&o));

    // --without google_auth --with audit_log
    let b = scratch("swapped");
    let o = nerva(&["new", b.to_str().unwrap(), "--from=local.site", "--without=google_auth", "--with=audit_log", &reg]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("features: audit_log (on), google_auth (off)"), "{}", out(&o));
    assert!(!b.join("infra/google_auth.nrv").exists() && b.join("infra/console_audit_log.nrv").exists());
    let comp = read(&b, "composition/main.nrv");
    assert!(comp.contains("bind AuditLog to ConsoleAuditLog") && !comp.contains("NullAuditLog"), "{comp}");
    assert!(read(&b, "infra/auth_provider_dispatch.nrv").contains("ProviderList(\"\")") && !read(&b, "nerva.toml").contains("[plugins.site]"));
    fill_slot(&b);
    let o = nerva(&["check", "--read-only", b.to_str().unwrap()]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));

    // an unknown feature is a usage error that creates nothing
    let c = scratch("unknown");
    let o = nerva(&["new", c.to_str().unwrap(), "--from", "local.site", "--with=nope", &reg]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("unknown feature `nope`") && err(&o).contains("audit_log, google_auth") && !c.exists(), "{}", err(&o));
}

#[test]
fn plugin_add_routes_to_a_second_provider_and_refuses_a_class_that_does_not_fit() {
    let url = registry();
    let app = scratch("plugin");
    let a = app.to_str().unwrap();
    assert!(nerva(&["new", a, "--from", "local.site", &format!("--registry={url}")]).status.success());
    fill_slot(&app);
    std::fs::write(app.join("infra/github_auth.nrv"), "import domain.auth_provider\n\nclass GithubAuth {\n  fn provider() -> ProviderName { ProviderName(\"github\") }\n\n  fn verify(token: Token) -> Option<Subject> {\n    if raw(token) == \"gh\" {\n      return Some(Subject(\"octo\"))\n    }\n    None\n  }\n}\n").unwrap();
    std::fs::write(app.join("infra/bad_auth.nrv"), "class BadAuth {\n  fn provider() -> text { \"bad\" }\n}\n").unwrap();
    let before = read(&app, "nerva.toml");
    let o = nerva(&["blueprint", "plugin", "add", "site.auth", "BadAuth", a]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("does not fit the contract `AuthProvider`; nothing was changed"), "{}", err(&o));
    assert_eq!(read(&app, "nerva.toml"), before);
    assert!(!app.join("tests/infra/bad_auth.nrvt").exists());
    assert_eq!(nerva(&["blueprint", "plugin", "add", "site.auth", "local.pkg", a]).status.code(), Some(1));
    assert_eq!(nerva(&["blueprint", "plugin", "add", "site.nope", "GithubAuth", a]).status.code(), Some(1));
    let o = nerva(&["blueprint", "plugin", "add", "site.auth", "GithubAuth", a]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(out(&nerva(&["blueprint", "plugin", "list", a])).contains("site.auth (AuthProvider): GoogleAuth, GithubAuth"));
    assert!(read(&app, "infra/auth_provider_dispatch.nrv").contains("GithubAuth.verify(token)") && app.join("tests/infra/github_auth.nrvt").exists());
    assert_eq!(nerva(&["blueprint", "plugin", "add", "site.auth", "GithubAuth", a]).status.code(), Some(1), "adding twice is refused");
    let o = nerva(&["test", a]);
    assert!(o.status.success() && out(&o).contains("GithubAuth names itself"), "{}{}", out(&o), err(&o));
    assert_eq!(nerva(&["blueprint", "plugin"]).status.code(), Some(2));
}
