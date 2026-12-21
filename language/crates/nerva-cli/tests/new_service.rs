//! `nerva new <dir> --service`: a layered HTTP service that checks, tests at 100% and has an executable `run.sh`.
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(BIN).args(args).output().unwrap()
}

#[test]
fn the_service_skeleton_is_clean_covered_and_runnable() {
    let dir = std::env::temp_dir().join("nerva-new-service").join("svc");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    let d = dir.to_str().unwrap();
    assert!(nerva(&["new", d, "--service"]).status.success());
    let check = nerva(&["check", d, "--read-only"]);
    assert!(check.status.success() && check.stdout.is_empty() && check.stderr.is_empty(), "{}{}", String::from_utf8_lossy(&check.stdout), String::from_utf8_lossy(&check.stderr));
    let test = nerva(&["test", d, "--coverage=100"]);
    assert!(test.status.success(), "{}{}", String::from_utf8_lossy(&test.stdout), String::from_utf8_lossy(&test.stderr));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("run.sh")).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111, "run.sh must be executable, mode {mode:o}");
    }
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

/// The skeleton and the "Serving HTTP" example in `nerva docs effects` are one program: a file of one is the same in the other.
#[test]
fn the_skeleton_is_the_documented_example() {
    let docs = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/agent/effects.md")).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/service");
    for file in ["domain/hit_store.nrv", "usecase/record_hit.nrv", "usecase/count_hits.nrv", "infra/state_hit_store.nrv", "host/server.nrv", "composition/main.nrv", "tests/usecase/record_hit.nrvt", "tests/host/server.nrvt", "tests/infra/state_hit_store.nrvt"] {
        let body = std::fs::read_to_string(root.join(file)).unwrap();
        assert!(docs.contains(&format!("```nrv {file}\n{body}```")), "{file} differs from its example in docs/agent/effects.md");
    }
}

#[test]
fn a_record_id_field_does_not_ask_for_a_domain_type() {
    let dir = std::env::temp_dir().join("nerva-new-service-id");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), "type Item {\n  id: integer,\n  order_id: integer,\n}\n\nclass Lab {\n\n  fn f(id: integer) -> integer { id }\n\n}\n").unwrap();
    let out = nerva(&["check", dir.to_str().unwrap(), "--read-only", "--format=json"]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(text.matches("R0701").count(), 2, "{text}"); // order_id and the id parameter, not the Item.id field
}
