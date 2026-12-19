//! Several blueprints in one app (RFC-055): `nerva new --from a --from b`, `nerva blueprint add`, the merged composition and
//! ARCHITECTURE.md, includes, picks, and the same behaviour from `nerva run` and a built binary.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HEADINGS: [&str; 8] = ["Context", "Decisions", "Layers", "Parts", "You own / the blueprint owns", "Extension points", "Operations", "Replacing a part"];

fn nerva(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).env_remove("NERVA_TOKEN").env_remove("NERVA_REGISTRY").output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn write(p: PathBuf, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn world(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-compose-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// A blueprint folder `w/<name>` (package `acme.<name>`) with these files, ready to adopt: guidance, architecture, BLUEPRINT.json.
fn blueprint(w: &Path, name: &str, extra: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = w.join(name);
    write(d.join("nerva.toml"), &format!("[project]\ntype = \"blueprint\"\n\n[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nowner = \"acme\"\n{extra}"));
    write(d.join("ARCHITECTURE.md"), &HEADINGS.iter().map(|h| format!("## {h}\ntext\n")).collect::<String>());
    write(d.join("GUIDANCE.md"), &format!("Guidance of {name}.\n"));
    for (p, c) in files {
        write(d.join(p), c);
    }
    let o = nerva(&["blueprint", "explain", d.to_str().unwrap(), "--write"]);
    assert!(o.status.success(), "{name}: {}", err(&o));
    d
}

/// A contract package the capability blueprints share (a blueprint cannot own a contract two of them provide).
fn audit_contract(w: &Path) {
    write(w.join("audit_contract/nerva.toml"), "[project]\ntype = \"contract\"\n\n[package]\nname = \"audit_contract\"\nversion = \"0.1.0\"\nowner = \"acme\"\n");
    write(w.join("audit_contract/domain/audit.nrv"), "contract Audit {\n  fn record(line: text) -> unit\n}\n");
}

fn shell(w: &Path) -> PathBuf {
    blueprint(w, "shell", "", &[("host/serve.nrv", "host Serve \"Says it is up\" {\n  fn run() needs Console { print(\"up\") }\n}\n"), ("composition/main.nrv", "import host.serve\n\ncomposition Shell {\n  start Serve\n}\n")])
}

fn audit(w: &Path, name: &str, class: &str, requires: &str) -> PathBuf {
    blueprint(
        w,
        name,
        &format!("\n[blueprint]\n{requires}\n[packages]\naudit_contract = \"../audit_contract\"\n"),
        &[(&format!("infra/{name}.nrv"), &format!("infra {class} satisfies Audit {{\n  fn record(line: text) -> unit {{ () }}\n}}\n")), ("composition/main.nrv", &format!("import domain.audit\nimport infra.{name}\n\ncomposition C {{\n  bind Audit to {class}\n}}\n"))],
    )
}

fn tree(d: &Path) -> Vec<(String, String)> {
    fn walk(root: &Path, d: &Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.push((p.strip_prefix(root).unwrap().to_string_lossy().into(), std::fs::read_to_string(&p).unwrap_or_default()));
            }
        }
    }
    let mut v = vec![];
    walk(d, d, &mut v);
    v.sort();
    v
}

fn read(app: &Path, f: &str) -> String {
    std::fs::read_to_string(app.join(f)).unwrap_or_else(|_| panic!("{f} is missing"))
}

#[test]
fn several_blueprints_are_merged_into_one_app_and_run_the_same_in_both_modes() {
    let w = world("merge");
    audit_contract(&w);
    let (s, a) = (shell(&w), audit(&w, "audit_a", "AuditA", ""));
    let app = w.join("app");
    let p = app.to_str().unwrap();
    let o = nerva(&["new", p, "--from", s.to_str().unwrap(), "--from", a.to_str().unwrap()]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let m = read(&app, "nerva.toml");
    assert!(m.contains("[blueprints]") && m.contains("shell = \"acme.shell@0.1.0\"") && m.contains("audit_a = \"acme.audit_a@0.1.0\""), "{m}");
    let lock = read(&app, "nerva.lock");
    assert_eq!(lock.matches("[[blueprint]]").count(), 2, "{lock}");
    let comp = read(&app, "composition/main.nrv");
    assert!(comp.contains("composition App") && comp.contains("start Serve") && comp.contains("bind Audit to AuditA") && !comp.contains("composition Shell"), "{comp}");
    assert!(comp.find("bind Audit").unwrap() < comp.find("start Serve").unwrap(), "binds go before start: {comp}");
    let arch = read(&app, "ARCHITECTURE.md");
    assert!(arch.contains("Guidance of shell.") && arch.contains("Guidance of audit_a.") && arch.contains("<!-- nerva:blueprint audit_a end -->"), "{arch}");
    let o = nerva(&["check", p]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    // both modes behave the same (CLAUDE.md)
    let run = nerva(&["run", p]);
    assert!(run.status.success() && out(&run).trim() == "up", "{}{}", out(&run), err(&run));
    let bin = w.join("app-bin");
    let b = nerva(&["build", p, &format!("--out={}", bin.display())]);
    assert!(b.status.success(), "{}", err(&b));
    let ran = Command::new(&bin).output().unwrap();
    assert_eq!(out(&ran), out(&run));

    // a third blueprint into the existing app
    let c = audit(&w, "audit_c", "AuditC", "");
    let before = tree(&app);
    let o = nerva(&["blueprint", "add", c.to_str().unwrap(), p]);
    assert_eq!(o.status.code(), Some(1), "Audit is bound already: {}{}", out(&o), err(&o));
    assert!(err(&o).contains("--bind=Audit") && tree(&app) == before, "nothing is written when it is refused: {}", err(&o));
    // the same blueprint twice is refused too
    let o = nerva(&["blueprint", "add", a.to_str().unwrap(), p]);
    assert!(!o.status.success() && err(&o).contains("already adopted") && tree(&app) == before, "{}", err(&o));
    // --bind picks the new one: the bind line is replaced and the app records its pick
    let o = nerva(&["blueprint", "add", c.to_str().unwrap(), p, "--bind=Audit"]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(read(&app, "composition/main.nrv").contains("bind Audit to AuditC") && !read(&app, "composition/main.nrv").contains("AuditA"));
    assert!(read(&app, "nerva.toml").contains("[bind]\nAudit = \"audit_c\""));
    assert_eq!(read(&app, "nerva.lock").matches("[[blueprint]]").count(), 3);
    let o = nerva(&["check", p]);
    assert!(o.status.success(), "the pick settles E0638: {}{}", out(&o), err(&o));

    // detach: its marked block goes, its files stay
    let o = nerva(&["blueprint", "detach", "audit_a", p]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(!read(&app, "ARCHITECTURE.md").contains("Guidance of audit_a.") && read(&app, "ARCHITECTURE.md").contains("Guidance of audit_c.") && app.join("infra/audit_a.nrv").is_file());
    assert!(!read(&app, "nerva.toml").contains("audit_a"));
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn an_existing_file_is_never_overwritten_and_nothing_is_half_written() {
    let w = world("clash");
    audit_contract(&w);
    let (s, a) = (shell(&w), audit(&w, "audit_a", "AuditA", ""));
    let app = w.join("app");
    let p = app.to_str().unwrap();
    assert!(nerva(&["new", p, "--from", s.to_str().unwrap()]).status.success());
    write(app.join("infra/audit_a.nrv"), "// mine\n");
    let before = tree(&app);
    let o = nerva(&["blueprint", "add", a.to_str().unwrap(), p]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("infra/audit_a.nrv") && err(&o).contains("nothing was written"), "{}", err(&o));
    assert_eq!(tree(&app), before);
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn requires_includes_and_cycles() {
    let w = world("includes");
    audit_contract(&w);
    let needy = audit(&w, "needy", "Needy", "requires = [\"Audit\"]\n");
    // `needy` also provides Audit itself in this fixture; drop its bind so it only requires
    write(needy.join("composition/main.nrv"), "import domain.audit\n\ncomposition C {\n}\n");
    assert!(nerva(&["blueprint", "explain", needy.to_str().unwrap(), "--write"]).status.success());
    let app = w.join("app");
    let p = app.to_str().unwrap();
    assert!(nerva(&["new", p, "--from", needy.to_str().unwrap()]).status.success());
    let e = err(&nerva(&["check", "--read-only", p]));
    assert!(e.contains("E0629") && e.contains("Audit"), "{e}");
    let a = audit(&w, "audit_a", "AuditA", "");
    assert!(nerva(&["blueprint", "add", a.to_str().unwrap(), p]).status.success());
    assert!(!err(&nerva(&["check", "--read-only", p])).contains("E0629"));

    // includes: each included blueprint becomes its own entry, found as a sibling folder
    let (s, a2) = (shell(&w), audit(&w, "audit_b", "AuditB", ""));
    let _ = a2;
    blueprint(&w, "whole", "\n[blueprint]\nincludes = [\"acme.shell@0.1.0\", \"acme.audit_b@0.1.0\"]\n", &[]);
    let _ = s;
    let app2 = w.join("app2");
    let o = nerva(&["new", app2.to_str().unwrap(), "--from", w.join("whole").to_str().unwrap()]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let m = read(&app2, "nerva.toml");
    assert!(m.contains("shell =") && m.contains("audit_b =") && m.contains("whole ="), "{m}");
    assert_eq!(read(&app2, "nerva.lock").matches("[[blueprint]]").count(), 3);
    assert!(nerva(&["check", app2.to_str().unwrap()]).status.success());

    // a cycle is refused and writes nothing
    blueprint(&w, "loop_a", "\n[blueprint]\nincludes = [\"acme.loop_b@0.1.0\"]\n", &[]);
    blueprint(&w, "loop_b", "\n[blueprint]\nincludes = [\"acme.loop_a@0.1.0\"]\n", &[]);
    let app3 = w.join("app3");
    let o = nerva(&["new", app3.to_str().unwrap(), "--from", w.join("loop_a").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("include cycle") && !app3.exists(), "{}", err(&o));
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn flags_belong_to_the_from_before_them() {
    let w = world("flags");
    let s = shell(&w);
    let app = w.join("app");
    let o = nerva(&["new", app.to_str().unwrap(), "--with=x", "--from", s.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("belongs after the `--from`") && !app.exists(), "{}", err(&o));
    let o = nerva(&["new", app.to_str().unwrap(), "--from", s.to_str().unwrap(), "--with=nope"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("unknown feature `nope`") && !app.exists(), "{}", err(&o));
    let _ = std::fs::remove_dir_all(&w);
}
