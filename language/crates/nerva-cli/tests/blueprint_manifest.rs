//! `BLUEPRINT.json`, `nerva blueprint explain|prompt` and the publish-time validation (RFC-053).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HEADINGS: [&str; 8] = ["Context", "Decisions", "Layers", "Parts", "You own / the blueprint owns", "Extension points", "Operations", "Replacing a part"];

const MANIFEST: &str = "[project]\ntype = \"blueprint\"\n\n[package]\nname = \"site\"\nversion = \"0.1.0\"\nowner = \"acme\"\ndescription = \"A tiny site\"\n\n[blueprint]\nslots = [{ usecase = \"SitePages\", file = \"usecase/site_pages.nrv\" }]\nstarter = [\"usecase/site_pages.nrv\", \"tests/usecase/site_pages.nrvt\"]\n";
const LOCK: &str = "roots = [\"acme.pay@1.2.0\"]\n\n[[package]]\nowner = \"acme\"\nname = \"pay\"\nversion = \"1.2.0\"\nsha256 = \"abc\"\ndependencies = []\nregistry = \"http://127.0.0.1:9/api/v1\"\n";

fn blueprint(name: &str, manifest: &str, lock: Option<&str>) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-bpman-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let arch: String = HEADINGS.iter().map(|h| format!("## {h}\ntext\n")).collect();
    let mut files = vec![
        ("nerva.toml", manifest.to_string()),
        ("ARCHITECTURE.md", arch),
        ("GUIDANCE.md", "Uses the built-in HTTP server.\n".into()),
        ("host/serve.nrv", "import std.http\nimport usecase.site_pages\n\nhost Serve \"Serves the pages on the port in PORT\" {\n  fn run() needs Http, Env { http_serve(self.port(), self.handle, 0) }\n\n  private fn handle(_method: text, path: text, _body: text) -> HttpResponse {\n    match SitePages.run(path) {\n      Ok(page) => HttpResponse(200, page),\n      Err(e) => HttpResponse(404, e),\n    }\n  }\n\n  private fn port() -> integer needs Env {\n    match to_integer(env_or(\"PORT\", \"8080\")) {\n      Some(n) => n,\n      None => 8080,\n    }\n  }\n}\n".into()),
        ("usecase/site_pages.nrv", "usecase SitePages \"Renders the pages\" {\n  fn run(page: text) -> Result<text, text> { Ok(\"page \" + page) }\n}\n".into()),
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

fn nerva(args: &[&str], dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(dir).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn explain_write_is_stable_and_json_matches_the_file() {
    let d = blueprint("stable", MANIFEST, None);
    assert!(nerva(&["blueprint", "explain", "--write"], &d).status.success());
    let first = std::fs::read_to_string(d.join("BLUEPRINT.json")).unwrap();
    assert!(nerva(&["blueprint", "explain", "--write"], &d).status.success());
    assert_eq!(first, std::fs::read_to_string(d.join("BLUEPRINT.json")).unwrap());
    assert!(first.ends_with("}\n") && first.starts_with("{\n  \"schema_version\": 2,\n  \"blueprint\": {"));
    // keys keep the order of the spec
    let order = ["schema_version", "blueprint", "parts", "provides", "requires", "includes", "slots", "settings", "read_first", "owns", "guidance", "architecture"];
    let at: Vec<usize> = order.iter().map(|k| first.find(&format!("\n  \"{k}\"")).unwrap()).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{first}");
    let envelope: serde_json::Value = serde_json::from_str(&out(&nerva(&["blueprint", "explain", "--format=json"], &d))).unwrap();
    assert_eq!(envelope["schema_version"], 1);
    assert_eq!(envelope["diagnostics"], serde_json::json!([]));
    assert_eq!(envelope["result"], serde_json::from_str::<serde_json::Value>(&first).unwrap());
    let r = &envelope["result"];
    assert_eq!(r["blueprint"]["name"], "acme.site");
    assert_eq!(r["slots"][0]["kind"], "usecase");
    assert_eq!(r["slots"][0]["operations"][0]["signature"], "run(page: text) -> Result<text, text>");
    assert_eq!(r["slots"][0]["id"], "site.site_pages");
    assert_eq!(r["owns"]["paths"], serde_json::json!(["host/serve.nrv"]), "composition and starters are not copied");
    assert_eq!(r["owns"]["app"][4], "usecase/site_pages.nrv");
    assert_eq!(r["guidance"], "Uses the built-in HTTP server.\n");
    assert_eq!(r["settings"][0], serde_json::json!({"name": "PORT", "function": "Serve.port", "file": "host/serve.nrv", "default": "8080"}));
    assert_eq!(r["read_first"][0], "ARCHITECTURE.md");
    assert_eq!(r["read_first"][2], "usecase/site_pages.nrv");
    assert!(!r["read_first"].as_array().unwrap().iter().any(|f| f == "BLUEPRINT.json"));
}

#[test]
fn explain_refuses_what_is_not_a_blueprint_or_is_inconsistent() {
    let app = blueprint("app", "[project]\ntype = \"app\"\n", None);
    let o = nerva(&["blueprint", "explain"], &app);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("not a blueprint"), "{}", err(&o));
    let ghost = blueprint("ghost", &MANIFEST.replace("SitePages\", file = \"usecase/site_pages.nrv", "Pages\", file = \"usecase/pages.nrv"), None);
    assert!(err(&nerva(&["blueprint", "explain"], &ghost)).contains("starter file `usecase/pages.nrv`"));
    let nostarter = blueprint("nostarter", &MANIFEST.replace("\"tests/usecase/site_pages.nrvt\"", "\"tests/usecase/gone.nrvt\""), None);
    assert!(err(&nerva(&["blueprint", "explain"], &nostarter)).contains("tests/usecase/gone.nrvt"));
    assert_eq!(nerva(&["blueprint", "frob"], &app).status.code(), Some(2));
}

#[test]
fn package_needs_a_current_blueprint_json() {
    let d = blueprint("publish", MANIFEST, None);
    for cmd in ["package", "publish"] {
        let o = nerva(&[cmd], &d);
        assert_eq!(o.status.code(), Some(1), "{cmd}");
        assert!(err(&o).contains("BLUEPRINT.json is missing") && err(&o).contains("blueprint explain"), "{}", err(&o));
    }
    assert!(nerva(&["blueprint", "explain", "--write"], &d).status.success());
    let ok = nerva(&["package", "--body"], &d);
    assert!(ok.status.success(), "{}", err(&ok));
    assert!(out(&ok).contains("\"path\":\"BLUEPRINT.json\""));
    // a change in the code makes the file stale
    let host = std::fs::read_to_string(d.join("host/serve.nrv")).unwrap();
    std::fs::write(d.join("host/serve.nrv"), host.replace("\"8080\"", "\"9090\"")).unwrap();
    let o = nerva(&["package", "--body"], &d);
    assert!(err(&o).contains("BLUEPRINT.json is out of date") && err(&o).contains("9090"), "{}", err(&o));
}

#[test]
fn parts_come_from_the_lock_and_the_lock_must_satisfy_the_manifest() {
    let with_dep = format!("{MANIFEST}\n[dependencies]\npay = \"acme.pay@^1.0\"\n");
    let no_lock = blueprint("nolock", &with_dep, None);
    let o = nerva(&["blueprint", "explain"], &no_lock);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("nerva.lock") && err(&o).contains("nerva fetch"), "{}", err(&o));
    let d = blueprint("lock", &with_dep, Some(LOCK));
    let j: serde_json::Value = serde_json::from_str(&out(&nerva(&["blueprint", "explain", "--format=json"], &d))).unwrap();
    assert_eq!(j["result"]["parts"][0], serde_json::json!({"ref": "acme.pay", "requirement": "^1.0", "version": "1.2.0", "kind": "package", "sha256": "abc", "registry": "http://127.0.0.1:9/api/v1"}));
    // the requirement moves on, the lock does not
    let stale = blueprint("stale", &with_dep.replace("^1.0", "^2.0"), Some(LOCK));
    let o = nerva(&["blueprint", "explain"], &stale);
    assert!(err(&o).contains("no version of acme.pay that satisfies") && err(&o).contains("nerva fetch"), "{}", err(&o));
}

#[test]
fn prompt_lists_the_facts_and_every_heading() {
    let d = blueprint("prompt", &format!("{MANIFEST}\n[dependencies]\npay = \"acme.pay@^1.0\"\n"), Some(LOCK));
    let o = nerva(&["blueprint", "prompt"], &d);
    assert!(o.status.success(), "{}", err(&o));
    let p = out(&o);
    for h in HEADINGS {
        assert!(p.contains(&format!("## {h}")), "{h}");
    }
    for fact in ["acme.pay@1.2.0", "SitePages", "PORT", "run(page: text"] {
        assert!(p.contains(fact), "{fact}\n{p}");
    }
}
