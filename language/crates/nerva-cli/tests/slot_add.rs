//! `nerva blueprint slots` and `nerva blueprint fill <name.slot>`: the status of an app's blueprint slots and a skeleton for an unfilled one.
use std::path::PathBuf;
use std::process::{Command, Output};

fn nerva(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).env("NERVA_TOOLCHAIN_ACTIVE", "1").output().unwrap()
}

fn app(name: &str, slots: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-slot-add-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for (f, t) in files {
        std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
        std::fs::write(d.join(f), t).unwrap();
    }
    // the slots belong to the blueprint: a folder next to the app, named in nerva.lock, not the app's manifest
    std::fs::write(d.join("nerva.toml"), "[project]\ntype = \"app\"\n\n[blueprints]\nsite = \"acme.site@0.1.0\"\n").unwrap();
    std::fs::create_dir_all(d.join("bp")).unwrap();
    let json = format!("{{\"slots\": [{slots}]}}");
    std::fs::write(d.join("bp/BLUEPRINT.json"), &json).unwrap();
    let sum = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(json.as_bytes()));
    std::fs::write(d.join("nerva.lock"), format!("[[blueprint]]\nname = \"site\"\nid = \"acme.site@0.1.0\"\nsha256 = \"{sum}\"\nsource = \"bp\"\n")).unwrap();
    d
}

#[test]
fn a_usecase_slot_gets_a_skeleton_that_checks_and_then_reads_as_filled() {
    let d = app("usecase", "{\"kind\": \"usecase\", \"class\": \"SitePages\", \"operations\": [{\"signature\": \"run(page: text) -> Result<text, text>\"}]}", &[]);
    let p = d.to_str().unwrap();
    let status = nerva(&["blueprint", "slots", p]);
    assert_eq!(status.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&status.stdout).contains("site.site_pages (usecase SitePages): not filled"));
    let add = nerva(&["blueprint", "fill", "site.site_pages", p]);
    assert!(add.status.success(), "{}{}", String::from_utf8_lossy(&add.stdout), String::from_utf8_lossy(&add.stderr));
    let written = std::fs::read_to_string(d.join("usecase/site_pages.nrv")).unwrap();
    assert!(written.contains("fills site.site_pages") && written.contains("Err(\"not implemented\")"), "{written}");
    let status = nerva(&["blueprint", "slots", p]);
    assert!(status.status.success());
    assert!(String::from_utf8_lossy(&status.stdout).contains("filled by SitePages at usecase/site_pages.nrv:1"));
    let again = nerva(&["blueprint", "fill", "site.site_pages", p]);
    assert_eq!(again.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&again.stderr).contains("already filled"));
}

#[test]
fn a_contract_slot_gets_an_infra_skeleton_with_the_contract_imported() {
    let d = app("contract", "{\"kind\": \"contract\", \"contract\": \"Pages\", \"class\": \"SitePages\"}", &[("domain/pages.nrv", "contract Pages {\n  fn home() -> text\n}\n")]);
    let add = nerva(&["blueprint", "fill", "site.site_pages", d.to_str().unwrap()]);
    assert!(add.status.success(), "{}{}", String::from_utf8_lossy(&add.stdout), String::from_utf8_lossy(&add.stderr));
    let written = std::fs::read_to_string(d.join("infra/site_pages.nrv")).unwrap();
    assert!(written.contains("import domain.pages") && written.contains("infra SitePages satisfies Pages fills site.site_pages"), "{written}");
}

#[test]
fn an_unknown_slot_lists_the_known_ones_and_a_type_with_no_placeholder_is_refused() {
    let d = app("refuse", "{\"kind\": \"usecase\", \"class\": \"SitePages\", \"operations\": [{\"signature\": \"run(page: text) -> Shape\"}]}", &[]);
    let unknown = nerva(&["blueprint", "fill", "nothing", d.to_str().unwrap()]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("site.site_pages"));
    let refused = nerva(&["blueprint", "fill", "site.site_pages", d.to_str().unwrap()]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("no plain placeholder") && !d.join("usecase/site_pages.nrv").exists());
}

fn check(d: &std::path::Path) -> (Option<i32>, String) {
    let o = nerva(&["check", d.to_str().unwrap(), "--read-only"]);
    (o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
}

#[test]
fn the_slots_are_the_blueprints_so_editing_the_app_cannot_drop_them() {
    let slot = "{\"kind\": \"usecase\", \"class\": \"SitePages\", \"operations\": [{\"signature\": \"run(page: text) -> Result<text, text>\"}]}";
    let d = app("tamper", slot, &[]);
    assert!(check(&d).1.contains("E0622"), "an unfilled slot is reported");
    // removing the recorded blueprint from the manifest does not switch the check off
    std::fs::write(d.join("nerva.toml"), "[project]\ntype = \"app\"\n").unwrap();
    let (code, err) = check(&d);
    assert_eq!(code, Some(1));
    assert!(err.contains("E0628") && err.contains("blueprint detach"), "{err}");
    // detaching is its own step: slots are no longer checked
    std::fs::write(d.join("nerva.toml"), "[project]\ntype = \"app\"\n\n[blueprints]\nsite = \"acme.site@0.1.0\"\n").unwrap();
    let out = nerva(&["blueprint", "detach", "site", d.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!std::fs::read_to_string(d.join("nerva.toml")).unwrap().contains("blueprints"));
    assert!(!std::fs::read_to_string(d.join("nerva.lock")).unwrap().contains("[[blueprint]]"));
    assert_eq!(check(&d).0, Some(0));
}

#[test]
fn a_kept_copy_that_no_longer_matches_the_lock_is_refused() {
    let d = app("copy", "{\"kind\": \"usecase\", \"class\": \"SitePages\", \"operations\": []}", &[]);
    let text = "{\"slots\": []}";
    std::fs::create_dir_all(d.join(".nerva/blueprints/site")).unwrap();
    std::fs::write(d.join(".nerva/blueprints/site/BLUEPRINT.json"), text).unwrap();
    let sum = {
        use std::io::Write;
        let mut c = Command::new("shasum").args(["-a", "256"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        String::from_utf8_lossy(&c.wait_with_output().unwrap().stdout).split_whitespace().next().unwrap().to_string()
    };
    std::fs::write(d.join("nerva.lock"), format!("[[blueprint]]\nname = \"site\"\nid = \"acme.site@0.1.0\"\nsha256 = \"{sum}\"\n")).unwrap();
    assert_eq!(check(&d).0, Some(0), "the pinned copy is used");
    std::fs::write(d.join(".nerva/blueprints/site/BLUEPRINT.json"), "{\"slots\": [{\"kind\": \"class\", \"class\": \"X\", \"operations\": []}]}").unwrap();
    let (code, err) = check(&d);
    assert_eq!(code, Some(1));
    assert!(err.contains("E0628") && err.contains("does not match nerva.lock"), "{err}");
}
