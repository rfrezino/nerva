use std::path::PathBuf;
use std::process::{Command, Output};

const HEADINGS: [&str; 8] = ["Context", "Decisions", "Layers", "Parts", "You own / the blueprint owns", "Extension points", "Operations", "Replacing a part"];

fn project(name: &str, ty: &str, arch: Option<String>) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-bparch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("nerva.toml"), format!("[project]\ntype = \"{ty}\"\n\n[package]\nname = \"site\"\nversion = \"0.1.0\"\nowner = \"acme\"\n")).unwrap();
    if let Some(a) = arch {
        std::fs::write(d.join("ARCHITECTURE.md"), a).unwrap();
        std::fs::write(d.join("GUIDANCE.md"), "Uses nothing special.\n").unwrap();
    }
    d
}

fn doc(skip: &str) -> String {
    HEADINGS.iter().filter(|h| **h != skip).map(|h| format!("## {h}\ntext\n")).collect()
}

fn package(dir: &PathBuf, cmd: &str) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_nerva"));
    c.arg(cmd).arg(dir);
    if cmd == "package" {
        c.arg("--body");
    }
    c.output().unwrap()
}

#[test]
fn a_blueprint_ships_architecture_md() {
    let d = project("ok", "blueprint", Some(doc("")));
    assert!(Command::new(env!("CARGO_BIN_EXE_nerva")).args(["blueprint", "explain"]).arg(&d).arg("--write").output().unwrap().status.success());
    let o = package(&d, "package");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("\"path\":\"ARCHITECTURE.md\""));
}

#[test]
fn a_blueprint_without_the_document_or_headings_is_refused() {
    for (n, arch, want) in [("nofile", None, "Context, Decisions"), ("nohead", Some(doc("Operations")), "sections: Operations;")] {
        let d = project(n, "blueprint", arch);
        for cmd in ["package", "publish"] {
            let o = package(&d, cmd);
            assert_eq!(o.status.code(), Some(1), "{n} {cmd}");
            let e = String::from_utf8_lossy(&o.stderr);
            assert!(e.contains(want) && e.contains("nerva blueprint prompt"), "{n} {cmd}: {e}");
        }
    }
}

#[test]
fn other_types_do_not_ship_it() {
    let d = project("pkg", "package", Some(doc("")));
    let o = package(&d, "package");
    assert!(o.status.success() && !String::from_utf8_lossy(&o.stdout).contains("ARCHITECTURE.md"));
}
