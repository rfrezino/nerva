use std::process::Command;

fn check(case: &str) -> bool {
    let dir = format!("{}/../../conformance/cases/{case}/input", env!("CARGO_MANIFEST_DIR"));
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", &dir]).output().unwrap().status.success()
}

#[test]
fn warnings_and_recommendations_do_not_fail_a_build() {
    assert!(check("structure/unused_binding"));
    assert!(check("types/domain_type_recommendation"));
}

#[test]
fn errors_fail_a_build() {
    assert!(!check("structure/import_cycle"));
    assert!(!check("composition/missing_binding"));
}

mod common;
