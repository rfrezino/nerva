//! A blueprint may use contracts and packages that sit in another folder (`[packages]`), for local work:
//! `explain` lists them, `new --from <folder>` carries them into the app, and `publish` refuses them.
use std::path::{Path, PathBuf};
use std::process::Command;

const HEADINGS: [&str; 8] = ["Context", "Decisions", "Layers", "Parts", "You own / the blueprint owns", "Extension points", "Operations", "Replacing a part"];

fn nerva(args: &[&str], cwd: &Path) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).current_dir(cwd).env("NERVA_HOME", cwd.join("home")).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

fn write(p: PathBuf, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

#[test]
fn parts_in_other_folders_reach_the_app() {
    let w = std::env::temp_dir().join(format!("nerva-folderparts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&w);
    // a contract in one folder, an implementation in another
    write(w.join("parts/greeting/nerva.toml"), "[project]\ntype = \"contract\"\n\n[package]\nname = \"greeting\"\nversion = \"0.3.0\"\nowner = \"acme\"\n");
    write(w.join("parts/greeting/domain/greeter.nrv"), "type Person = text\ntype Greeting = text\n\ncontract Greeter {\n  fn greet(who: Person) -> Greeting\n}\n");
    write(w.join("parts/polite/nerva.toml"), "[project]\ntype = \"package\"\n\n[package]\nname = \"polite\"\nversion = \"0.2.0\"\nowner = \"acme\"\n");
    write(w.join("parts/polite/infra/polite_greeter.nrv"), "import domain.greeter\n\nclass PoliteGreeter satisfies Greeter {\n  fn greet(who: Person) -> Greeting { Greeting(\"Good day, \" + raw(who) + \".\") }\n}\n");
    // the blueprint wires them; its parts are folders next to it
    let b = w.join("site");
    write(b.join("nerva.toml"), "[project]\ntype = \"blueprint\"\n\n[package]\nname = \"site\"\nversion = \"0.1.0\"\nowner = \"acme\"\n\n[blueprint]\nguidance = \"GUIDANCE.md\"\n\n[packages]\ngreeting = \"../parts/greeting\"\npolite = \"../parts/polite\"\n");
    write(b.join("host/greet.nrv"), "import domain.greeter\n\nhost Greet \"Prints a greeting\" needs Greeter {\n  fn run() needs Console {\n    print(raw(Greeter.greet(Person(\"Ada\"))))\n  }\n}\n");
    write(b.join("composition/main.nrv"), "import domain.greeter\nimport host.greet\nimport infra.polite_greeter\n\ncomposition Site {\n  bind Greeter to PoliteGreeter\n  start Greet\n}\n");
    write(b.join("GUIDANCE.md"), "Uses the greeting parts.\n");
    write(b.join("ARCHITECTURE.md"), &HEADINGS.iter().map(|h| format!("## {h}\ntext\n")).collect::<String>());
    let (code, _, err) = nerva(&["check", b.to_str().unwrap()], &w);
    assert_eq!(code, 0, "the blueprint checks against its folder parts: {err}");

    // explain lists them with the version found in each folder
    let (code, out, err) = nerva(&["blueprint", "explain", b.to_str().unwrap(), "--write"], &w);
    assert_eq!(code, 0, "{out}{err}");
    let json = std::fs::read_to_string(b.join("BLUEPRINT.json")).unwrap();
    assert!(json.contains("\"ref\": \"greeting\"") && json.contains("\"version\": \"0.3.0\"") && json.contains("\"kind\": \"contract\"") && json.contains("folder:../parts/greeting"), "{json}");
    assert!(json.contains("\"guidance\": \"Uses the greeting parts.\\n\"") && json.contains("\"paths\": [\n      \"host/greet.nrv\""), "{json}");
    assert!(json.contains("\"ref\": \"polite\"") && json.contains("\"version\": \"0.2.0\""), "{json}");

    // the app made from the folder keeps the parts (relative to itself) and runs
    let app = w.join("app");
    let (code, out, err) = nerva(&["new", app.to_str().unwrap(), "--from", "site"], &w);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("the files the blueprint copied are yours"), "{out}");
    let manifest = std::fs::read_to_string(app.join("nerva.toml")).unwrap();
    assert!(manifest.contains("[packages]") && manifest.contains("\"../parts/greeting\""), "{manifest}");
    let (code, out, err) = nerva(&["run", app.to_str().unwrap()], &w);
    assert_eq!((code, out.trim()), (0, "Good day, Ada."), "{err}");

    // a registry cannot serve a folder: publishing is refused, with the way out
    let (code, _, err) = nerva(&["publish", b.to_str().unwrap()], &w);
    assert_eq!(code, 1);
    assert!(err.contains("[packages]") && err.contains("[dependencies]"), "{err}");
    let _ = std::fs::remove_dir_all(&w);
}
