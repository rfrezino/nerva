//! Package instances: private scopes (the diamond) and versioned imports, in `nerva run` and in a built binary.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn nerva(args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).arg(path).output().unwrap()
}

fn both(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

const LOCK: &str = r#"roots = ["acme.x@0.1.0", "acme.x@0.2.0", "acme.y@1.0.0"]

[[package]]
owner = "acme"
name = "x"
version = "0.1.0"
sha256 = "00"
dependencies = []

[[package]]
owner = "acme"
name = "x"
version = "0.2.0"
sha256 = "00"
dependencies = []

[[package]]
owner = "acme"
name = "y"
version = "1.0.0"
sha256 = "00"
dependencies = ["acme.x@0.2.0"]
"#;

/// Hand-installed `acme.x` 0.1.0 and 0.2.0 (a type, a class, a contract and an implementation each) and
/// `acme.y` 1.0.0, which imports `domain.rows` plainly and has `acme.x@0.2.0` as its private scope.
fn project(name: &str, lock: &str, imports: &str, body: &str, extra: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-mv-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write(&dir, "nerva.toml", "[dependencies]\n");
    write(&dir, "nerva.lock", lock);
    for v in ["0.1.0", "0.2.0"] {
        let n = &v[2..3];
        let d = format!(".nerva/deps/acme.x@{v}");
        write(&dir, &format!("{d}/domain/rows.nrv"), &format!("type Row {{ n: integer }}\n\nclass Rows {{\n  fn label() -> text {{ \"x{n}\" }}\n  fn make() -> Row {{ Row({n}) }}\n}}\n"));
        write(&dir, &format!("{d}/domain/store.nrv"), &format!("contract Store {{\n  fn get() -> integer\n}}\n"));
        write(&dir, &format!("{d}/infrastructure/mem.nrv"), &format!("import domain.store\n\nclass Mem satisfies Store {{\n  fn get() -> integer {{ {n}0 }}\n}}\n"));
    }
    write(&dir, ".nerva/deps/acme.y@1.0.0/application/use_x.nrv", "import domain.rows\n\n// \"Rows\" in a comment stays\nclass UseX {\n  fn label() -> text { Rows.label() + \"Rows\" }\n}\n");
    write(&dir, "composition/app.nrv", &format!("{imports}\n{extra}\nclass App {{\n  fn main() needs Console {{ {body} }}\n}}\n\napplication Demo {{\n  start App.main\n}}\n"));
    dir
}

const BOTH: &str = "import domain.rows from acme.x version \"^0.1\" as x01\nimport domain.rows from acme.x version \"^0.2\" as x02\n";

fn run_and_build(dir: &Path, want: &str) {
    let check = nerva(&["check"], dir);
    assert!(check.status.success(), "{}", both(&check));
    let run = nerva(&["run"], dir);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), want, "{}", both(&run));
    let bin = dir.join("app-bin");
    let build = nerva(&["build", &format!("--out={}", bin.display())], dir);
    assert!(build.status.success(), "{}", both(&build));
    let out = Command::new(&bin).current_dir(std::env::temp_dir()).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), want, "binary: {}", both(&out));
}

#[test]
fn the_diamond_runs_with_private_scopes() {
    // the app uses x 0.1 (plain import, root scope); y uses x 0.2 (its scope): both classes are called Rows
    let lock = LOCK.replace("roots = [\"acme.x@0.1.0\", \"acme.x@0.2.0\", ", "roots = [\"acme.x@0.1.0\", ");
    let dir = project("diamond", &lock, "import domain.rows\nimport application.use_x", "print(Rows.label() + UseX.label())", "");
    run_and_build(&dir, "x1x2Rows");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn two_versions_in_one_file_call_different_code() {
    let dir = project("two", LOCK, &format!("{BOTH}import application.use_x"), "print(x01.Rows.label() + x02.Rows.label() + UseX.label())", "");
    run_and_build(&dir, "x1x2x2Rows");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_contract_is_bound_and_called_through_an_alias() {
    let imports = format!("{BOTH}import infrastructure.mem from acme.x version \"^0.2\" as m02\nimport domain.store from acme.x version \"^0.2\" as s02");
    let dir = project("contract", LOCK, &imports, "print(to_text(Store.get()))", "");
    // `bind` in the composition names the aliased contract and implementation
    let app = std::fs::read_to_string(dir.join("composition/app.nrv")).unwrap().replace("fn main() needs Console { print(to_text(Store.get())) }", "fn main() needs s02.Store, Console { print(to_text(s02.Store.get())) }").replace("start App.main", "bind s02.Store to m02.Mem\n  start App.main");
    write(&dir, "composition/app.nrv", &app);
    run_and_build(&dir, "20");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_plain_import_with_two_versions_is_ambiguous() {
    let lock = LOCK.replace("dependencies = [\"acme.x@0.2.0\"]", "dependencies = [\"acme.x@0.1.0\", \"acme.x@0.2.0\"]");
    let dir = project("ambiguous", &lock, "import domain.rows", "print(\"x\")", "");
    let out = both(&nerva(&["check"], &dir));
    assert!(out.contains("E0005") && out.contains("`domain.acme_x_v0_1_0.rows`") && out.contains("`domain.acme_x_v0_2_0.rows`"), "{out}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn no_matching_version_is_e0005() {
    let dir = project("none", LOCK, "import domain.rows from acme.x version \"^0.3\" as x03", "print(\"x\")", "");
    let out = both(&nerva(&["check"], &dir));
    assert!(out.contains("E0005") && out.contains("no `acme.x` matching `^0.3` in scope; have 0.1.0, 0.2.0"), "{out}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_undeclared_name_through_an_alias_is_e0101() {
    let dir = project("undeclared", LOCK, BOTH, "print(x01.Nope.label())", "");
    let out = both(&nerva(&["check"], &dir));
    assert!(out.contains("E0101") && out.contains("`Nope`"), "{out}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn types_of_different_versions_are_distinct() {
    let dir = project("types", LOCK, BOTH, "print(to_text(T.take(x01.Rows.make())))", "\nclass T {\n  fn take(r: x02.Row) -> integer { r.n }\n}\n");
    let out = nerva(&["check"], &dir);
    assert!(!out.status.success() && both(&out).contains("E02"), "{}", both(&out));
    // the same version passes
    let ok = project("types-ok", LOCK, BOTH, "print(to_text(T.take(x02.Rows.make())))", "\nclass T {\n  fn take(r: x02.Row) -> integer { r.n }\n}\n");
    let out = nerva(&["run"], &ok);
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "2", "{}", both(&out));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&ok).ok();
}

#[test]
fn a_single_version_keeps_its_module_names() {
    let lock = "roots = [\"acme.x@0.1.0\"]\n\n[[package]]\nowner = \"acme\"\nname = \"x\"\nversion = \"0.1.0\"\nsha256 = \"00\"\ndependencies = []\n";
    let dir = project("single", lock, "import domain.rows", "print(Rows.label())", "");
    std::fs::remove_dir_all(dir.join(".nerva/deps/acme.x@0.2.0")).unwrap();
    std::fs::remove_dir_all(dir.join(".nerva/deps/acme.y@1.0.0")).unwrap();
    let run = nerva(&["run"], &dir);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "x1", "{}", both(&run));
    // the program has the unversioned module and class names
    let ir = both(&Command::new(env!("CARGO_BIN_EXE_nerva")).args(["check", "--dump=ast"]).arg(&dir).output().unwrap());
    assert!(!ir.contains("_v0_1_0"), "{ir}");
    // an alias works for a single version too
    write(&dir, "composition/app.nrv", "import domain.rows from acme.x version \"^0.1\" as x\n\nclass App {\n  fn main() needs Console { print(x.Rows.label()) }\n}\n\napplication Demo {\n  start App.main\n}\n");
    let run = nerva(&["run"], &dir);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "x1", "{}", both(&run));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn check_warns_about_a_direct_dependency_that_is_never_imported() {
    // acme.y is in the roots but the app only imports acme.x
    let dir = project("unused", LOCK, "import domain.rows from acme.x version \"0.1.0\" as x01\nimport domain.rows from acme.x version \"0.2.0\" as x02", "Console.print(x01.Rows.label() + x02.Rows.label())", "");
    let out = both(&nerva(&["check"], &dir));
    assert!(out.contains("W0710") && out.contains("acme.y@1.0.0"), "{out}");
    assert!(!out.contains("acme.x@0.1.0` is never"), "{out}");
}
