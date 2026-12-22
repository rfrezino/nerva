//! RFC-037 D6: `nerva review <path> <base-commit>` over a temp project with a two-commit git history.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    // scratch dirs sit under target/, inside this repo: stop git looking above them
    Command::new(env!("CARGO_BIN_EXE_nerva")).env("GIT_CEILING_DIRECTORIES", std::env::temp_dir()).args(args).output().unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-review-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(dir: &Path, files: &[(&str, &str)]) {
    for (n, t) in files {
        let p = dir.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["-c", "user.email=a@b.c", "-c", "user.name=n", "commit", "-q", "-m", "c"]);
}

const STORE: &str = "contract Store {\n  fn get(n: integer) -> integer\n}\n";
const GREET: &str = "import domain.store\n\nusecase Greet \"Greets a customer\" {\n  fn run(n: integer) -> integer needs Store { Store.get(n) + 1 }\n}\n";
const DB: &str = "import domain.store\n\ninfra Db satisfies Store {\n  fn get(n: integer) -> integer { Db.twice(n) + 1 }\n\n  private fn twice(n: integer) -> integer { n * 2 }\n}\n";
const APP: &str = "import usecase.greet\nimport domain.store\nimport infra.db\n\nclass Main {\n  fn main() needs Console, Store { print(to_text(Greet.run(1))) }\n}\n\ncomposition App {\n  bind Store to Db\n  start Main.main\n}\n";
const TEST: &str = "import usecase.greet\nimport domain.store\nimport infra.db\n\ntest for Greet {\n  test \"adds\" {\n    bind Store to Db\n    assert Greet.run(1) == 4\n  }\n}\n";

/// A project committed as base; `edit` then changes the working tree.
fn project(name: &str) -> PathBuf {
    let d = tmp(name);
    put(&d, &[("domain/store.nrv", STORE), ("usecase/greet.nrv", GREET), ("infra/db.nrv", DB), ("composition/app.nrv", APP), ("tests/usecase/greet.nrvt", TEST)]);
    git(&d, &["init", "-q", "."]);
    commit(&d);
    d
}

fn review(d: &Path, extra: &[&str]) -> (String, String, i32) {
    let mut args = vec!["review", d.to_str().unwrap(), "HEAD"];
    args.extend_from_slice(extra);
    let o = nerva(&args);
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap())
}

fn section<'a>(out: &'a str, head: &str) -> &'a str {
    // a section starts a line; "NEEDS REVIEW" is also written inside a plumbing line
    let at = if out.starts_with(head) { 0 } else { out.find(&format!("\n{head}")).unwrap_or_else(|| panic!("no {head} in {out}")) + 1 };
    let rest = &out[at..];
    let end = ["\nPRODUCT", "\nBUSINESS", "\nPLUMBING", "\nNEEDS REVIEW", "\nconfidence:"].iter().filter_map(|h| rest[1..].find(h).map(|i| i + 1)).min().unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn a_usecase_body_change_is_shown_in_full_with_its_tests() {
    let d = project("business");
    put(&d, &[("usecase/greet.nrv", &GREET.replace("+ 1", "+ 2"))]);
    let (out, err, code) = review(&d, &[]);
    assert_eq!(code, 0, "{err}");
    let b = section(&out, "BUSINESS");
    assert!(b.contains("function Greet.run  body changed") && !out.contains("Store.get(n)"), "no source in the text view: {out}");
    assert!(b.contains("run by: \"adds\""), "{out}");
    assert!(section(&out, "NEEDS REVIEW").contains("none"), "{out}");
    assert!(out.contains("confidence: complete  business: 1  plumbing: 0  needs review: 0  tests changed: 0"), "{out}");
}

#[test]
fn an_infra_body_change_collapses_to_one_sentence() {
    let d = project("plumbing");
    put(&d, &[("infra/db.nrv", &DB.replace("+ 1", "+ 2"))]);
    let (out, _, code) = review(&d, &[]);
    assert_eq!(code, 0);
    assert!(section(&out, "BUSINESS").contains("none"), "{out}");
    assert!(section(&out, "PLUMBING").contains("infra/db.nrv: body changed, contract signature unchanged"), "{out}");
    assert!(section(&out, "NEEDS REVIEW").contains("none"), "{out}");
}

#[test]
fn a_contract_signature_change_is_flagged() {
    let d = project("contract");
    put(&d, &[
        ("domain/store.nrv", "contract Store {\n  fn get(n: integer, m: integer) -> integer\n  fn put(n: integer) -> integer\n}\n"),
        ("usecase/greet.nrv", &GREET.replace("Store.get(n)", "Store.get(n, 1)")),
        ("infra/db.nrv", &DB.replace("fn get(n: integer)", "fn get(n: integer, m: integer)").replace("private fn", "fn put(n: integer) -> integer { n }\n\n  private fn")),
        ("tests/usecase/greet.nrvt", &TEST.replace("== 4", "== 3")),
    ]);
    let (out, err, code) = review(&d, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let n = section(&out, "NEEDS REVIEW");
    assert!(n.contains("operation `get` signature changed") && n.contains("gained operation `put`"), "{out}");
    assert!(section(&out, "BUSINESS").contains("contract Store"), "{out}");
}

#[test]
fn a_new_needs_is_flagged_and_the_plumbing_line_stays() {
    let d = project("needs");
    put(&d, &[("infra/db.nrv", &DB.replace("{ Db.twice(n) + 1 }", "needs Console { Db.twice(n) + 1 }"))]);
    let (out, _, _) = review(&d, &[]);
    assert!(section(&out, "NEEDS REVIEW").contains("Db.get") && section(&out, "NEEDS REVIEW").contains("Db.get can now use Console"), "{out}");
    assert!(section(&out, "PLUMBING").contains("Db.get"), "{out}");
}

#[test]
fn a_new_bind_and_a_description_change_are_flagged() {
    let d = project("bind");
    put(&d, &[("usecase/greet.nrv", &GREET.replace("Greets a customer", "Greets everyone"))]);
    let (out, err, _) = review(&d, &[]);
    assert!(section(&out, "NEEDS REVIEW").contains("The description of Greet was changed"), "{out}{err}");
    // another implementation bound to the same contract is a changed bind
    put(&d, &[("infra/other.nrv", "import domain.store\n\ninfra Other satisfies Store {\n  fn get(n: integer) -> integer { n }\n}\n")]);
    put(&d, &[("composition/app.nrv", &APP.replace("bind Store to Db", "bind Store to Other").replace("import infra.db", "import infra.other"))]);
    let (out, err, _) = review(&d, &[]);
    assert!(section(&out, "NEEDS REVIEW").contains("App: bind changed: Store from Db to Other"), "{out}{err}");
}

#[test]
fn a_file_moved_by_check_is_moved_not_removed_and_added() {
    let d = tmp("moved");
    put(&d, &[("misc/greet.nrv", "usecase Greet \"Greets\" {\n  fn run(n: integer) -> integer { n + 1 }\n}\n"), ("composition/main.nrv", "import misc.greet\n\nclass Main {\n  fn main() needs Console { print(to_text(Greet.run(1))) }\n}\n")]);
    git(&d, &["init", "-q", "."]);
    commit(&d);
    assert!(nerva(&["check", d.to_str().unwrap()]).status.success());
    let (out, err, code) = review(&d, &[]);
    // the base holds a misplaced usecase (E0510), so it does not check: exit 1, and the move is still a move
    assert_eq!(code, 1, "{err}");
    assert!(out.contains("base does not check"), "{out}");
    let b = section(&out, "BUSINESS");
    assert!(b.contains("Greet  moved") && !b.contains("added") && !b.contains("removed"), "{out}");
    assert!(b.contains("from: misc/greet.nrv"), "{out}");
}

#[test]
fn a_base_that_does_not_check_is_reported_not_a_panic() {
    let d = project("badbase");
    put(&d, &[("infra/db.nrv", "infra Db satisfies Store {\n  fn get( {\n")]);
    commit(&d);
    put(&d, &[("infra/db.nrv", DB.replace("+ 1", "+ 2").as_str())]);
    let (out, err, code) = review(&d, &[]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("base does not check"), "{out}");
    assert!(section(&out, "NEEDS REVIEW").contains("Db.get: base does not check, treated as needs review"), "{out}");
    assert!(section(&out, "PLUMBING").contains("Db.get  infra/db.nrv: base does not check, treated as needs review") && !out.contains("contract signature unchanged"), "{out}");
}

#[test]
fn a_head_that_does_not_check_exits_1() {
    let d = project("badhead");
    put(&d, &[("infra/db.nrv", "infra Db satisfies Store {\n  fn get( {\n")]);
    let (_, err, code) = review(&d, &[]);
    assert_eq!(code, 1);
    assert!(!err.is_empty());
}

#[test]
fn usage_errors_exit_2() {
    let d = project("usage");
    let p = d.to_str().unwrap();
    assert_eq!(nerva(&["review", p]).status.code(), Some(2), "no base");
    assert_eq!(nerva(&["review", p, "nope"]).status.code(), Some(2), "unknown revision");
    assert_eq!(nerva(&["review", p, "--format=json"]).status.code(), Some(2), "a flag is not a revision");
    let plain = tmp("nogit");
    put(&plain, &[("domain/store.nrv", STORE)]);
    assert_eq!(nerva(&["review", plain.to_str().unwrap(), "HEAD"]).status.code(), Some(2), "not a git repo");
    assert_eq!(nerva(&["review", d.join("domain/store.nrv").to_str().unwrap(), "HEAD"]).status.code(), Some(2), "a file");
}

#[test]
fn review_never_writes() {
    let d = project("readonly");
    // a non-canonical edit that `check` would rewrite
    put(&d, &[("usecase/greet.nrv", "import domain.store\nusecase Greet \"Greets a customer\" {\n    fn run(n: integer) -> integer needs Store { Store.get(n)   + 2 }\n}\n")]);
    let snap = |d: &Path| -> BTreeMap<String, (String, std::time::SystemTime)> {
        fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, (String, std::time::SystemTime)>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(base, &p, out);
                } else {
                    out.insert(p.strip_prefix(base).unwrap().to_string_lossy().into_owned(), (std::fs::read_to_string(&p).unwrap_or_default(), std::fs::metadata(&p).unwrap().modified().unwrap()));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(d, d, &mut out);
        out
    };
    let before = snap(&d);
    let (_, err, code) = review(&d, &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(snap(&d), before);
}

#[test]
fn review_json_keys_are_stable() {
    let d = project("json");
    put(&d, &[("usecase/greet.nrv", &GREET.replace("+ 1", "+ 2")), ("infra/db.nrv", &DB.replace("n * 2", "n * 3")), ("tests/usecase/greet.nrvt", &TEST.replace("adds", "adds one"))]);
    let (out, err, code) = review(&d, &["--format=json"]);
    assert_eq!(code, 0, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let keys = |x: &serde_json::Value| x.as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(",");
    let r = &v["result"];
    assert_eq!(keys(r), "business,needs_review,plumbing,product,summary");
    assert_eq!(keys(&r["business"][0]), "after,before,change,description,file,from,kind,layer,name,pure,tests");
    assert_eq!(keys(&r["plumbing"][0]), "change,file,from,kind,layer,name,sentence,tests");
    assert_eq!(keys(&r["summary"]), "base_checks,business,confidence,needs_review,plumbing,tests_changed");
    assert_eq!(r["summary"]["tests_changed"], 1);
    // a needs-review entry
    put(&d, &[("usecase/greet.nrv", &GREET.replace("Greets a customer", "Greets everyone"))]);
    let v: serde_json::Value = serde_json::from_str(&review(&d, &["--format=json"]).0).unwrap();
    assert_eq!(keys(&v["result"]["needs_review"][0]), "file,name,reason");
}

fn host(body: &str, needs: &str) -> String {
    format!("import std.text\n\nhost Cli \"Runs the command line\" {{\n  fn run() -> unit needs {needs} {{\n{body}\n  }}\n}}\n")
}

/// A project with a host reading `A`; `edit` rewrites the host in the working tree.
fn host_project(name: &str, needs: &str, body: &str) -> PathBuf {
    let d = project(name);
    put(&d, &[("host/cli.nrv", &host(body, needs))]);
    commit(&d);
    d
}

const ONE_READ: &str = "    print(env_or(\"A\", \"\"))";

#[test]
fn a_second_env_read_in_a_host_is_flagged() {
    let d = host_project("reads2", "Console, Env", ONE_READ);
    put(&d, &[("host/cli.nrv", &host(&format!("{ONE_READ}\n    print(env_or(\"B\", \"\"))"), "Console, Env"))]);
    let (out, err, _) = review(&d, &[]);
    let n = section(&out, "NEEDS REVIEW");
    assert!(n.contains("Cli.run") && n.contains("gained reads env_or(\"B\")") && !n.contains("env_or(\"A\")"), "{out}{err}");
    assert!(section(&out, "PLUMBING").contains("changed, see NEEDS REVIEW"), "{out}");
}

#[test]
fn a_config_load_in_a_host_is_flagged() {
    let d = host_project("reads-config", "Console, Env, Config", ONE_READ);
    put(&d, &[("host/cli.nrv", &host(&format!("{ONE_READ}\n    let c = config_load(TextOps.lines(\"\"), TextOps.lines(\"\"))"), "Console, Env, Config"))]);
    let (out, err, _) = review(&d, &[]);
    assert!(section(&out, "NEEDS REVIEW").contains("gained reads config_load(?)"), "{out}{err}");
}

#[test]
fn a_new_env_need_is_reported_once() {
    let d = host_project("reads-once", "Console", "    print(\"x\")");
    put(&d, &[("host/cli.nrv", &host(ONE_READ, "Console, Env"))]);
    let (out, err, _) = review(&d, &[]);
    let n = section(&out, "NEEDS REVIEW");
    assert!(n.contains("can now use Env") && !n.contains("gained reads"), "{out}{err}");
}

#[test]
fn an_unchanged_or_removed_read_is_not_flagged() {
    let d = host_project("reads-same", "Console, Env", &format!("{ONE_READ}\n    print(env_or(\"B\", \"\"))"));
    put(&d, &[("host/cli.nrv", &host(ONE_READ, "Console, Env"))]);
    let (out, err, _) = review(&d, &[]);
    assert!(section(&out, "NEEDS REVIEW").contains("none"), "{out}{err}");
    assert!(section(&out, "PLUMBING").contains("body changed, contract signature unchanged"), "{out}");
}

#[test]
fn a_new_usecase_with_needs_is_not_flagged() {
    let d = project("new-usecase");
    put(&d, &[("usecase/other.nrv", "import domain.store\n\nusecase Other \"Another\" {\n  fn run(n: integer) -> integer needs Store { Store.get(n) }\n}\n")]);
    let (out, err, _) = review(&d, &[]);
    assert!(section(&out, "NEEDS REVIEW").contains("none"), "{out}{err}");
    assert!(section(&out, "BUSINESS").contains("Other.run") && section(&out, "BUSINESS").contains("added"), "{out}");
}

mod common;

#[test]
fn product_says_what_changed_for_a_user_one_line_per_usecase() {
    let d = project("product");
    let product = |d: &Path| section(&review(d, &[]).0, "PRODUCT").to_string();
    assert!(product(&d).contains("no change to any usecase"));
    put(&d, &[("usecase/greet.nrv", &GREET.replace("+ 1", "+ 2"))]);
    assert!(product(&d).contains("behaviour changed  Greet: Greets a customer"), "{}", product(&d));
    put(&d, &[("usecase/greet.nrv", &GREET.replace("Greets a customer", "Greets everyone"))]);
    assert!(product(&d).contains("description changed  Greet\n    from: Greets a customer\n    to:   Greets everyone"), "{}", product(&d));
    // plumbing alone is not a product change
    put(&d, &[("usecase/greet.nrv", GREET), ("infra/db.nrv", &DB.replace("n * 2", "n * 3"))]);
    assert!(product(&d).contains("no change to any usecase"), "{}", product(&d));
    put(&d, &[("usecase/wave.nrv", "usecase Wave \"Waves\" {\n  fn run() -> integer { 1 }\n}\n")]);
    assert!(product(&d).contains("new  Wave: Waves"), "{}", product(&d));
}

#[test]
fn a_new_contract_is_one_thing_to_check_with_its_wiring_and_callers() {
    let d = project("group");
    put(&d, &[
        ("domain/log.nrv", "contract Log {\n  fn note(n: integer) needs Console\n}\n"),
        ("infra/console_log.nrv", "import domain.log\n\ninfra ConsoleLog satisfies Log {\n  fn note(n: integer) needs Console { print(to_text(n)) }\n}\n"),
        ("usecase/greet.nrv", "import domain.store\nimport domain.log\n\nusecase Greet \"Greets a customer\" {\n  fn run(n: integer) -> integer needs Store, Log, Console {\n    Log.note(n)\n    Store.get(n) + 1\n  }\n}\n"),
        ("composition/app.nrv", &APP.replace("import infra.db\n", "import infra.db\nimport domain.log\nimport infra.console_log\n").replace("Console, Store {", "Console, Store, Log {").replace("bind Store to Db\n", "bind Store to Db\n  bind Log to ConsoleLog\n")),
        ("tests/usecase/greet.nrvt", &TEST.replace("import infra.db\n", "import infra.db\nimport domain.log\nimport infra.console_log\n").replace("bind Store to Db\n", "bind Store to Db\n    bind Log to ConsoleLog\n").replace("test \"adds\" {\n", "test \"adds and notes\" {\n    bind Console to MemConsole\n")),
    ]);
    let (out, err, code) = review(&d, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let n = section(&out, "NEEDS REVIEW");
    assert!(n.contains("(1 to check)") && n.contains("1. Greet.run now calls Log.note, on a new contract"), "{out}");
    assert!(n.contains("Log runs ConsoleLog, which uses Console") && n.contains("can now use Console: "), "{out}");
    let p = section(&out, "PRODUCT");
    assert!(p.contains("test added: \"adds and notes\"") && p.contains("test removed: \"adds\""), "{out}");
}
