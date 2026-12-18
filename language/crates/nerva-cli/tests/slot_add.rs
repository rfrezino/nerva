//! `nerva blueprint slots` and `nerva blueprint add <slot>`: the status of an app's blueprint slots and a skeleton for an unfilled one.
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
    std::fs::write(d.join("nerva.toml"), format!("[project]\ntype = \"app\"\nblueprint = \"acme.site@0.1.0\"\n\n[blueprint]\nslots = [{slots}]\n")).unwrap();
    d
}

#[test]
fn a_usecase_slot_gets_a_skeleton_that_checks_and_then_reads_as_filled() {
    let d = app("usecase", "{ usecase = \"SitePages\", ops = [\"run(page: text) -> Result<text, text>\"] }", &[]);
    let p = d.to_str().unwrap();
    let status = nerva(&["blueprint", "slots", p]);
    assert_eq!(status.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&status.stdout).contains("site_pages (usecase SitePages): not filled"));
    let add = nerva(&["blueprint", "add", "site_pages", p]);
    assert!(add.status.success(), "{}{}", String::from_utf8_lossy(&add.stdout), String::from_utf8_lossy(&add.stderr));
    let written = std::fs::read_to_string(d.join("usecase/site_pages.nrv")).unwrap();
    assert!(written.contains("fills site_pages") && written.contains("Err(\"not implemented\")"), "{written}");
    let status = nerva(&["blueprint", "slots", p]);
    assert!(status.status.success());
    assert!(String::from_utf8_lossy(&status.stdout).contains("filled by SitePages at usecase/site_pages.nrv:1"));
    let again = nerva(&["blueprint", "add", "site_pages", p]);
    assert_eq!(again.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&again.stderr).contains("already filled"));
}

#[test]
fn a_contract_slot_gets_an_infra_skeleton_with_the_contract_imported() {
    let d = app("contract", "{ contract = \"Pages\", class = \"SitePages\" }", &[("domain/pages.nrv", "contract Pages {\n  fn home() -> text\n}\n")]);
    let add = nerva(&["blueprint", "add", "site_pages", d.to_str().unwrap()]);
    assert!(add.status.success(), "{}{}", String::from_utf8_lossy(&add.stdout), String::from_utf8_lossy(&add.stderr));
    let written = std::fs::read_to_string(d.join("infra/site_pages.nrv")).unwrap();
    assert!(written.contains("import domain.pages") && written.contains("infra SitePages satisfies Pages fills site_pages"), "{written}");
}

#[test]
fn an_unknown_slot_lists_the_known_ones_and_a_type_with_no_placeholder_is_refused() {
    let d = app("refuse", "{ usecase = \"SitePages\", ops = [\"run(page: text) -> Shape\"] }", &[]);
    let unknown = nerva(&["blueprint", "add", "nothing", d.to_str().unwrap()]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("site_pages"));
    let refused = nerva(&["blueprint", "add", "site_pages", d.to_str().unwrap()]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("no plain placeholder") && !d.join("usecase/site_pages.nrv").exists());
}
