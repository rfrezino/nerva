//! `examples/website_blueprint`: the shipped `BLUEPRINT.json` is current, the package builds, the README has the flow.
//! Offline: needs only `nerva.lock`. `check` and `test` also need the fetched parts (`.nerva/deps`, gitignored), so they run
//! only where `nerva fetch examples/website_blueprint` was run.
use std::path::PathBuf;
use std::process::{Command, Output};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/website_blueprint")
}

fn nerva(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(dir()).env_remove("NERVA_TOKEN").output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn shipped_blueprint_json_equals_explain() {
    let o = nerva(&["blueprint", "explain", "--format=json"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let envelope: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let shipped: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir().join("BLUEPRINT.json")).unwrap()).unwrap();
    assert_eq!(envelope["result"], shipped);
}

#[test]
fn package_body_validates_and_ships_the_documents() {
    let o = nerva(&["package", "--body"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let body: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(body.get("blueprint").is_none(), "a blueprint is told apart by its path, not a flag");
    let files = body["files"].to_string();
    for f in ["ARCHITECTURE.md", "GUIDANCE.md", "BLUEPRINT.json", "usecase/site_pages.nrv"] {
        assert!(files.contains(f), "{f} not shipped: {files}");
    }
}

#[test]
fn checks_and_tests_pass_when_parts_are_fetched() {
    if !dir().join(".nerva/deps").exists() {
        eprintln!("skipped: run `nerva fetch examples/website_blueprint` to fetch the parts");
        return;
    }
    for cmd in ["check", "test"] {
        let o = nerva(&[cmd]);
        assert!(o.status.success(), "{cmd}: {}{}", text(&o.stdout), text(&o.stderr));
    }
}

#[test]
fn readme_has_the_publish_and_scaffold_commands() {
    let readme = std::fs::read_to_string(dir().join("README.md")).unwrap();
    for c in ["nerva publish examples/website_blueprint", "nerva new my-site --from local.site", "nerva blueprint explain"] {
        assert!(readme.contains(c), "README lacks `{c}`");
    }
}
