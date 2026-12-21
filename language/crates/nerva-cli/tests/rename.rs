//! `nerva explain --refs` and `nerva rename` (RFC-029): the reference table, every kind of symbol, every refusal,
//! atomic writes, interpreter/binary parity and the round-trip property over the example projects.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_nerva");
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");

fn tmp(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("nerva-rename-{}-{tag}-{}", "tmp", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn project(tag: &str) -> PathBuf {
    let dir = tmp(tag);
    for (p, text) in FILES {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    dir
}

fn nerva(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn json(args: &[&str]) -> (i32, Value) {
    let o = nerva(&[args, &["--format=json"]].concat());
    (o.status.code().unwrap(), serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(&o))))
}

/// Every file's bytes and modification time, to prove a refusal wrote nothing.
fn snapshot(dir: &Path) -> BTreeMap<String, (Vec<u8>, std::time::SystemTime)> {
    let mut out = BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, (Vec<u8>, std::time::SystemTime)>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().into_owned(), (std::fs::read(&p).unwrap(), e.metadata().unwrap().modified().unwrap()));
            }
        }
    }
    walk(dir, dir, &mut out);
    out
}

fn contents(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    snapshot(dir).into_iter().map(|(k, v)| (k, v.0)).collect()
}

/// 1-based line and character column of the first `needle` in a project file.
fn at(dir: &Path, file: &str, needle: &str) -> (u64, u64) {
    let src = std::fs::read_to_string(dir.join(file)).unwrap();
    let i = src.find(needle).unwrap_or_else(|| panic!("`{needle}` not in {file}"));
    let before = &src[..i];
    (before.matches('\n').count() as u64 + 1, before.rsplit('\n').next().unwrap().chars().count() as u64 + 1)
}

fn sites(v: &Value) -> BTreeSet<(String, u64, u64, u64)> {
    let list: Vec<Value> = if v["result"]["references"].is_array() {
        v["result"]["references"].as_array().unwrap().clone()
    } else {
        v["result"]["files"].as_array().unwrap().iter().flat_map(|f| f["sites"].as_array().unwrap().iter().map(|s| {
            let mut s = s.clone();
            s["file"] = f["file"].clone();
            s
        })).collect()
    };
    // a `self` site is only a reference: rename leaves its text alone
    list.iter().filter(|s| s["kind"] != "self").map(|s| (s["file"].as_str().unwrap().to_string(), s["line"].as_u64().unwrap(), s["col"].as_u64().unwrap(), s["len"].as_u64().unwrap())).collect()
}

const SYMBOLS: &[&str] = &[
    "Orders", "Orders.place", "Orders.sum_all", "Web.handle", "Orders.fanout", "Store", "Store.save", "MemStore", "OtherStore", "Order", "Order.total", "Order.customer", "Cents", "CustomerId", "Shop", "App.main", "Web",
    "Orders.place#cents", "Orders.place#order", "Orders.sum_all#acc", "Orders.sum_all#x", "Orders.sum_all#v", "Orders.fanout#t", "Audit",
];

#[test]
fn explain_refs_equals_the_sites_rename_dry_run_reports() {
    let dir = project("equal");
    let d = dir.to_str().unwrap();
    for sym in SYMBOLS {
        let (code, refs) = json(&["explain", d, sym, "--refs"]);
        assert_eq!(code, 0, "explain {sym}: {refs}");
        let (code, dry) = json(&["rename", d, sym, "zz_new", "--dry-run"]);
        assert_eq!(code, 0, "rename {sym}: {dry}");
        assert_eq!(dry["result"]["dry_run"], true);
        assert_eq!(dry["result"]["applied"], false);
        assert_eq!(sites(&refs), sites(&dry), "{sym}");
        assert!(!sites(&refs).is_empty());
    }
    assert_eq!(contents(&dir), contents(&project("equal-fresh")), "a dry run writes nothing");
}

#[test]
fn explain_without_refs_is_unchanged_and_refs_only_appends() {
    let dir = project("plain");
    let d = dir.to_str().unwrap();
    for sym in ["Orders", "Orders.place"] {
        // stdout only: diagnostics go to stderr
        let out = |a: &[&str]| String::from_utf8_lossy(&nerva(a).stdout).to_string();
        let plain = out(&["explain", d, sym]);
        let with = out(&["explain", d, sym, "--refs"]);
        assert!(!plain.contains("composition/app.nrv:7:"), "{plain}");
        assert!(with.starts_with(plain.trim_end()), "refs must only append\n{with}");
        assert!(with.contains("tests/usecase/orders.nrvt:") && with.contains("declaration"), "{with}");
    }
    // records and contracts are explained now
    let out = nerva(&["explain", d, "Order"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("Order (record) domain/shapes.nrv"), "{}", text(&out));
    let out = nerva(&["explain", d, "Store"]);
    assert!(text(&out).contains("Store (contract)"), "{}", text(&out));
    let (_, v) = json(&["explain", d, "Orders.place", "--refs"]);
    let kinds: BTreeSet<&str> = v["result"]["references"].as_array().unwrap().iter().map(|r| r["kind"].as_str().unwrap()).collect();
    assert!(["declaration", "call"].iter().all(|k| kinds.contains(k)), "{kinds:?}");
    assert!(v["result"]["references"].as_array().unwrap().iter().any(|r| r["in"] == "Orders.run" && r["kind"] == "call"));
}

#[test]
fn explain_refs_covers_every_kind_of_use() {
    let dir = project("kinds");
    let d = dir.to_str().unwrap();
    let kinds = |sym: &str| -> BTreeSet<String> {
        let (_, v) = json(&["explain", d, sym, "--refs"]);
        v["result"]["references"].as_array().unwrap().iter().map(|r| r["kind"].as_str().unwrap().to_string()).collect()
    };
    let has = |sym: &str, want: &[&str]| {
        let got = kinds(sym);
        for w in want {
            assert!(got.contains(*w), "{sym} lacks `{w}`: {got:?}");
        }
    };
    has("Orders", &["declaration", "call", "self", "test_target"]);
    has("Orders.sum_all", &["declaration", "spawn", "test_fn", "call"]);
    has("Web.handle", &["declaration", "fn_ref"]);
    has("Store", &["declaration", "needs", "satisfies", "bind", "call"]);
    has("Store.save", &["declaration", "call"]);
    has("MemStore", &["declaration", "bind"]);
    has("Order", &["declaration", "type", "call"]);
    has("Order.total", &["declaration", "field"]);
    has("Cents", &["declaration", "type", "call"]);
    has("Shop", &["declaration", "test_target"]);
    has("App.main", &["declaration", "start"]);
    has("Orders.sum_all#xs", &["declaration", "local"]);
    has("Orders.sum_all#v", &["declaration", "local"]);
}

fn assert_clean(dir: &Path) {
    let d = dir.to_str().unwrap();
    let check = nerva(&["check", "--read-only", d]);
    assert!(check.status.success(), "{}", text(&check));
    assert!(!text(&check).contains("E0901"), "files must stay formatted: {}", text(&check));
    let test = nerva(&["test", d]);
    assert!(test.status.success() && text(&test).contains("4 passed, 0 failed"), "{}", text(&test));
}

#[test]
fn rename_of_every_kind_edits_every_site_and_round_trips() {
    for (sym, new) in [
        ("Orders", "Ledger"), ("Orders.sum_all", "total_all"), ("Web.handle", "serve_it"), ("Store", "Vault"), ("Store.save", "persist"), ("MemStore", "Mem"), ("Order", "Receipt"),
        ("Order.total", "sum"), ("Cents", "Pennies"), ("CustomerId", "Cid"), ("Shop", "Market"), ("Orders.place#cents", "amount"), ("Orders.sum_all#acc", "running"), ("Orders.sum_all#x", "item"), ("Orders.sum_all#v", "val"), ("Orders.fanout#t", "task"),
        ("App.main", "begin"), ("Audit", "Ledger2"), ("Orders.pair#a", "n"),
    ] {
        let dir = project("each");
        let before = contents(&dir);
        let d = dir.to_str().unwrap();
        let (code, v) = json(&["rename", d, sym, new]);
        assert_eq!(code, 0, "{sym}: {v}");
        assert_eq!(v["result"]["applied"], true, "{sym}");
        assert!(v["result"]["edits"].as_u64().unwrap() >= 1, "{sym}: {v}");
        assert_ne!(contents(&dir), before, "{sym}");
        assert_clean(&dir);
        let back = match sym.rsplit_once(['.', '#']) {
            Some((head, _)) if sym.contains('#') => format!("{head}#{new}"),
            Some((head, _)) => format!("{head}.{new}"),
            None => new.to_string(),
        };
        let old = sym.rsplit(['.', '#']).next().unwrap();
        let (code, v) = json(&["rename", d, &back, old]);
        assert_eq!(code, 0, "{sym} back: {v}");
        assert_eq!(contents(&dir), before, "{sym}: rename and rename back must be byte-identical");
    }
}

#[test]
fn a_longer_name_that_changes_how_blocks_fit_leaves_files_formatted() {
    let dir = project("long");
    let d = dir.to_str().unwrap();
    let long = "a_function_with_a_name_long_enough_to_push_one_line_blocks_over_the_width_limit";
    let (code, v) = json(&["rename", d, "Orders.count", long]);
    assert_eq!(code, 0, "{v}");
    assert!(v["result"]["reformatted"].as_array().unwrap().iter().any(|f| f == "usecase/orders.nrv"), "{v}");
    let check = nerva(&["check", "--read-only", d]);
    assert!(check.status.success() && !text(&check).contains("E0901"), "{}", text(&check));
    let (code, _) = json(&["rename", d, &format!("Orders.{long}"), "count"]);
    assert_eq!(code, 0);
    assert_eq!(contents(&dir), contents(&project("long-fresh")));
}

#[test]
fn text_output_lists_each_site_then_the_next_command() {
    let dir = project("text");
    let d = dir.to_str().unwrap();
    let out = nerva(&["rename", d, "Orders.count", "tally"]);
    assert!(out.status.success(), "{}", text(&out));
    let t = text(&out);
    assert!(t.contains("usecase/orders.nrv:") && t.contains("count -> tally (declaration)") && t.contains("tests/usecase/orders.nrvt:"), "{t}");
    assert!(t.trim_end().ends_with("run: nerva check <path>"), "{t}");
}

#[test]
fn the_path_last_form_works_like_the_positional_one() {
    let dir = project("flags");
    let d = dir.to_str().unwrap();
    let (code, v) = json(&["rename", "--symbol=Orders.count", "--to=tally", "--dry-run", d]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["symbol"], "Orders.count");
    assert_eq!(v["result"]["to"], "tally");
}

#[test]
fn comments_are_counted_not_edited() {
    let dir = project("comments");
    let f = dir.join("usecase/orders.nrv");
    let src = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, src.replace("  private fn count()", "  // count of the stored orders\n  private fn count()")).unwrap();
    let (code, v) = json(&["rename", dir.to_str().unwrap(), "Orders.count", "tally"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["not_edited"]["comments_mentioning"], 1);
    assert!(std::fs::read_to_string(&f).unwrap().contains("// count of the stored orders"));
}

fn refusal(dir: &Path, args: &[&str], code: &str, expect_at: Option<(&str, (u64, u64))>) -> Value {
    let before = snapshot(dir);
    let d = dir.to_str().unwrap();
    let (status, v) = json(&[&["rename", d], args].concat());
    assert_eq!(status, 1, "{args:?}: {v}");
    let diag = v["diagnostics"].as_array().unwrap().iter().find(|x| x["code"] == code).unwrap_or_else(|| panic!("no {code} in {v}")).clone();
    if let Some((file, (line, col))) = expect_at {
        assert_eq!((diag["file"].as_str().unwrap(), diag["line"].as_u64().unwrap(), diag["col"].as_u64().unwrap()), (file, line, col), "{diag}");
    }
    assert!(diag["suggested_fix"].is_string(), "{diag}");
    assert!(diag["message"].as_str().unwrap().contains("nothing was written") || code == "E1104", "{diag}");
    assert_eq!(snapshot(dir), before, "{args:?}: a refusal writes nothing (bytes and mtime)");
    // text mode prints the same refusal and exits 1
    let out = nerva(&[&["rename", d], args].concat());
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains(&format!("error[{code}]")), "{}", text(&out));
    diag
}

#[test]
fn refusals_name_the_code_the_place_and_the_fix() {
    let dir = project("refuse");
    let d = dir.to_str().unwrap();
    // usage: exit 2
    let out = nerva(&["rename", d, "Orders"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("rename needs <path> <symbol> <new-name>"));
    // not found, with a close match in the fix
    let diag = refusal(&dir, &["Order.totl", "x"], "E1101", None);
    assert!(diag["message"].as_str().unwrap().contains("cannot rename `Order.totl`: no class, record, contract, function or field with that name"));
    let diag = refusal(&dir, &["orders", "Ledger"], "E1101", None);
    assert!(diag["suggested_fix"].as_str().unwrap().contains("nerva explain"), "{diag}");
    // a name bound twice in one function: ambiguous, the other binding in `related`
    let (l, c) = at(&dir, "usecase/orders.nrv", "let t = 1");
    let diag = refusal(&dir, &["Orders.pair#t", "u"], "E1101", Some(("usecase/orders.nrv", (l, c + 4))));
    assert_eq!(diag["related"].as_array().unwrap().len(), 1, "{diag}");
    assert!(diag["related"][0]["line"].as_u64().unwrap() > l);
    // invalid new names
    for bad in ["let", "a.b", "1x", "", "Orders"] {
        let at_decl = at(&dir, "usecase/orders.nrv", "usecase Orders");
        refusal(&dir, &["Orders", bad], "E1102", Some(("usecase/orders.nrv", (at_decl.0, at_decl.1 + 8))));
    }
    refusal(&dir, &["Orders.place#cents", "Upper"], "E1102", None);
    // taken: points at the existing declaration, `related` is the symbol
    let (l, c) = at(&dir, "usecase/orders.nrv", "fn sum_all");
    let diag = refusal(&dir, &["Orders.place", "sum_all"], "E1102", Some(("usecase/orders.nrv", (l, c + 3))));
    assert_eq!(diag["related"].as_array().unwrap().len(), 1, "{diag}");
    assert!(diag["suggested_fix"].as_str().unwrap().contains("rename `sum_all` first"));
    let (l, c) = at(&dir, "usecase/orders.nrv", "xs: List");
    refusal(&dir, &["Orders.sum_all#acc", "xs"], "E1102", Some(("usecase/orders.nrv", (l, c))));
    refusal(&dir, &["Order", "Store"], "E1102", None);
    refusal(&dir, &["Order.total", "customer"], "E1102", None);
    refusal(&dir, &["Store.save", "count"], "E1102", None);
    refusal(&dir, &["Store", "Clock"], "E1102", None);
    // package, prelude and foreign symbols
    let diag = refusal(&dir, &["HttpResponse", "Reply"], "E1103", None);
    assert!(diag["message"].as_str().unwrap().contains("the prelude"), "{diag}");
    refusal(&dir, &["HttpReply.bytes", "raw_reply"], "E1103", None);
    // the result must still pass check: one `count` implements two contracts
    let diag = refusal(&dir, &["Store.count", "size"], "E1104", None);
    assert!(diag["message"].as_str().unwrap().contains("was undone") && diag["message"].as_str().unwrap().contains("E0603"), "{diag}");
    assert!(!diag["related"].as_array().unwrap().is_empty());
}

#[test]
fn a_project_that_already_fails_check_is_not_touched() {
    let dir = project("failing");
    let f = dir.join("domain/shapes.nrv");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("-> integer\n}\n\ncontract Audit", "-> integr\n}\n\ncontract Audit")).unwrap();
    let diag = refusal(&dir, &["Orders", "Ledger"], "E1104", None);
    assert!(diag["message"].as_str().unwrap().contains("error(s) before the change"), "{diag}");
    let (_, v) = json(&["rename", dir.to_str().unwrap(), "Orders", "Ledger"]);
    assert!(v["diagnostics"].as_array().unwrap().iter().any(|x| x["code"] == "E0102"), "the original errors are printed too: {v}");
}

#[test]
fn an_http_handler_that_is_not_a_literal_blocks_function_renames() {
    let dir = project("handler");
    let f = dir.join("web.nrv");
    std::fs::write(&f, "import std.http\n\nclass Web {\n\n  fn handle(method: text, path: text, body: text) -> HttpResponse {\n    HttpResponse(status: 200, body: method + path + body)\n  }\n\n  fn run() -> unit needs Http {\n    let h = \"Web.handle\"\n    http_serve(port: 8080, handler: h, limit: 1)\n  }\n\n}\n").unwrap();
    assert!(nerva(&["check", dir.to_str().unwrap()]).status.success());
    let (l, c) = at(&dir, "web.nrv", "h, limit: 1");
    let diag = refusal(&dir, &["Web.handle", "serve_it"], "E1104", Some(("web.nrv", (l, c))));
    assert!(diag["suggested_fix"].as_str().unwrap().contains("function reference `Class.fn`"));
}

#[cfg(unix)]
#[test]
fn an_unwritable_file_in_the_set_leaves_every_file_unchanged() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project("atomic");
    let locked = dir.join("infra");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::write(locked.join("probe"), "x").is_ok() {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        return; // running as a user the permission bits do not bind
    }
    let before = snapshot(&dir);
    let (code, v) = json(&["rename", dir.to_str().unwrap(), "MemStore", "Mem"]);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["diagnostics"][0]["code"], "E0005", "{v}");
    assert!(v["diagnostics"][0]["message"].as_str().unwrap().contains("file(s) already restored"));
    assert_eq!(snapshot(&dir), before);
    assert!(std::fs::read_dir(dir.join("composition")).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("tmp-")), "temp files are removed");
}

fn run_output(dir: &Path, bin: &Path) -> (String, String) {
    let ran = nerva(&["run", dir.to_str().unwrap()]);
    let built = Command::new(bin).output().unwrap();
    (String::from_utf8_lossy(&ran.stdout).into_owned(), String::from_utf8_lossy(&built.stdout).into_owned())
}

#[test]
fn run_and_a_built_binary_behave_the_same_before_and_after_a_rename() {
    let dir = project("parity");
    let bin = tmp("parity-bin").join("app");
    let d = dir.to_str().unwrap();
    let build = |dir: &Path| assert!(nerva(&["build", dir.to_str().unwrap(), &format!("--out={}", bin.display())]).status.success());
    build(&dir);
    let (ran, built) = run_output(&dir, &bin);
    assert_eq!(ran, "placed 1500\n");
    assert_eq!(built, ran, "interpreter and binary agree before");
    for (sym, new) in [("Orders.place", "put_order"), ("Orders", "Ledger"), ("MemStore", "Mem"), ("Order.total", "sum")] {
        assert_eq!(json(&["rename", d, sym, new]).0, 0, "{sym}");
    }
    build(&dir);
    assert_eq!(run_output(&dir, &bin), (ran.clone(), ran), "interpreter and binary agree after");
    let out = nerva(&["test", d]);
    assert!(text(&out).contains("4 passed"), "{}", text(&out));
}

fn copy_project(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "node_modules" && name != "target" && !name.starts_with('.') {
                std::fs::create_dir_all(to.join(&name)).unwrap();
                copy_project(&p, &to.join(&name));
            }
        } else if name.ends_with(".nrv") || name == "nerva.toml" || name == "nerva.lock" || name == "SOLUTION.json" {
            std::fs::write(to.join(&name), std::fs::read(&p).unwrap()).unwrap();
        }
    }
}

/// The names a project declares, read from `check --dump=ast` (not from the reference table): the symbols to rename.
fn declared(dir: &Path) -> Vec<String> {
    let (_, v) = json(&["check", dir.to_str().unwrap(), "--dump=ast"]);
    let mut out = vec![];
    for f in v["result"]["files"].as_array().unwrap() {
        for item in f["items"].as_array().unwrap() {
            let name = item["name"].as_str().unwrap_or_default().to_string();
            match item["kind"].as_str().unwrap() {
                "type" | "contract" | "application" => out.push(name.clone()),
                "record" => {
                    out.push(name.clone());
                    out.extend(item["fields"].as_array().unwrap().iter().map(|x| format!("{name}.{}", x["name"].as_str().unwrap())));
                }
                "class" => {
                    out.push(name.clone());
                    for m in item["members"].as_array().unwrap().iter().filter(|m| m["kind"] == "fn") {
                        let fnname = format!("{name}.{}", m["name"].as_str().unwrap());
                        for p in m["params"].as_array().unwrap() {
                            out.push(format!("{fnname}#{}", p["name"].as_str().unwrap()));
                        }
                        for s in m["body"]["stmts"].as_array().unwrap().iter().filter(|s| s["kind"] == "let") {
                            out.push(format!("{fnname}#{}", s["name"].as_str().unwrap()));
                        }
                        out.push(fnname);
                    }
                }
                _ => {}
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Rename every declared symbol and rename it back: the project must be byte-identical afterwards.
fn round_trip(root: &Path, rel: &str, cap: usize) -> (usize, usize) {
    let work = tmp("trip");
    let dir = work.join(rel);
    std::fs::create_dir_all(&dir).unwrap();
    copy_project(&root.join(rel), &dir);
    // packages the project points at live beside it
    for pkg in ["registry_items/packages/mysql", "registry_items/packages/postgres", "registry_items/packages/pg_calls", "registry_items/packages/google_sign_in", "registry_items/solutions/api_shell", "registry_items/solutions/postgres_storage", "registry_items/solutions/google_identity"] {
        let to = work.join(pkg);
        std::fs::create_dir_all(&to).unwrap();
        copy_project(&root.join(pkg), &to);
    }
    let d = dir.to_str().unwrap();
    let before = contents(&dir);
    let all = declared(&dir);
    let stride = all.len().div_ceil(cap).max(1);
    let (mut applied, mut refused) = (0, 0);
    for (n, sym) in all.iter().enumerate().step_by(stride) {
        let upper = sym.chars().next().unwrap().is_uppercase() && !sym.contains('.') && !sym.contains('#');
        let new = if upper { format!("Zq{n}x") } else { format!("zq_{n}x") };
        let (code, v) = json(&["rename", d, sym, &new]);
        if code != 0 {
            let c = v["diagnostics"].as_array().unwrap().iter().map(|x| x["code"].as_str().unwrap()).collect::<Vec<_>>();
            assert!(c.iter().all(|c| ["E1101", "E1102", "E1103", "E1104"].contains(c)), "{rel}: renaming {sym}: {v}");
            assert_eq!(contents(&dir), before, "{rel}: {sym}: a refusal writes nothing");
            refused += 1;
            continue;
        }
        let check = nerva(&["check", "--read-only", d]);
        assert!(check.status.success() && !text(&check).contains("E0901"), "{rel}: after renaming {sym}: {}", text(&check));
        let back = match sym.rsplit_once(['.', '#']) {
            Some((head, _)) if sym.contains('#') => format!("{head}#{new}"),
            Some((head, _)) => format!("{head}.{new}"),
            None => new.clone(),
        };
        let old = sym.rsplit(['.', '#']).next().unwrap();
        let (code, v) = json(&["rename", d, &back, old]);
        assert_eq!(code, 0, "{rel}: {sym} back: {v}");
        assert!(contents(&dir) == before, "{rel}: renaming {sym} and back is not byte-identical");
        applied += 1;
    }
    (applied, refused)
}

#[test]
fn rename_and_back_is_byte_identical_for_the_example_projects() {
    let root = Path::new(ROOT);
    for (rel, cap) in [("examples/shared_log", 200)] {
        let (applied, refused) = round_trip(root, rel, cap);
        assert!(applied >= 1 && applied > refused, "{rel}: {applied} applied, {refused} refused");
    }
}

#[test]
fn rename_and_back_is_byte_identical_for_the_registry_service() {
    let (applied, refused) = round_trip(Path::new(ROOT), "services/registry", 40);
    assert!(applied >= 1 && applied > refused, "{applied} applied, {refused} refused");
}
// The fixture project: one of everything `rename` has to reach (RFC-029).
const FILES: &[(&str, &str)] = &[
    ("usecase/orders.nrv", r#"import domain.shapes

usecase Orders "Orders of the shop" {

  fn run() -> Result<integer, text> needs Store, Console {
    self.place(customer: CustomerId(7), cents: Cents(1500))
  }

  private fn count() -> integer needs Store { Store.count() }

  private fn fanout() -> integer needs Console {
    scope {
      let t = spawn self.sum_all(range(3))
      join(t)
    }
  }

  private fn pair(a: integer) -> integer {
    if a == 0 {
      let t = 1
      t
    } else {
      let t = 2
      t
    }
  }

  private fn place(customer: CustomerId, cents: Cents) -> Result<integer, text> needs Store {
    let order = Order(customer: customer, total: cents)
    let total = order.total
    Store.save(Order(customer: order.customer, total: total))
  }

  private fn sum_all(xs: List<integer>) -> integer needs Console {
    let acc = 0
    for x in xs {
      print(to_text(x))
    }
    match Some(acc) {
      Some(v) => v,
      None => 0,
    }
  }

}
"#),
    ("composition/app.nrv", r#"import usecase.orders
import domain.shapes
import infra.mem_store

class App {

  fn main() -> Result<unit, text> needs Store, Console {
    let n = Orders.run()?
    print("placed " + to_text(n))
    Ok(())
  }

}

composition Shop {
  bind Store to MemStore
  start App.main
}
"#),
    ("web.nrv", r#"import std.http

class Web {

  fn handle(method: text, path: text, body: text) -> HttpResponse {
    HttpResponse(status: 200, body: method + path + body)
  }

  fn run() -> unit needs Http { http_serve(port: 8080, handler: self.handle, limit: 1) }

}
"#),
    ("domain/shapes.nrv", r#"type CustomerId = integer

type Cents = integer

type Order {
  customer: CustomerId,
  total: Cents,
}

contract Store {
  fn save(order: Order) -> Result<integer, text>
  fn count() -> integer
}

contract Audit {
  fn count() -> integer
}
"#),
    ("infra/mem_store.nrv", r#"import domain.shapes

class MemStore satisfies Store, Audit {

  fn count() -> integer { 1 }

  fn save(order: Order) -> Result<integer, text> { Ok(raw(order.total)) }

}
"#),
    ("infra/other_store.nrv", r#"import domain.shapes

class OtherStore satisfies Store {

  fn count() -> integer { 2 }

  fn save(order: Order) -> Result<integer, text> { Ok(0) }

}
"#),
    ("tests/usecase/orders.nrvt", r#"import usecase.orders
import domain.shapes
import infra.mem_store
import infra.other_store

test for Orders {
  test fn count "Counts what the store holds" {
    bind Store to OtherStore
    assert Orders.count() == 2
  }

  test fn place "Places an order" {
    bind Store to MemStore
    assert Orders.place(customer: CustomerId(1), cents: Cents(5)) == Ok(5)
  }

  test fn sum_all "Sums" {
    bind Console to MemConsole
    assert Orders.sum_all(range(2)) == 0
  }
}
"#),
    ("tests/composition/app.nrvt", r#"import usecase.orders
import domain.shapes
import infra.other_store

test for Shop {
  test "Counts with the other store" {
    bind Store to OtherStore
    bind Console to MemConsole
    assert Orders.run() == Ok(0)
  }
}
"#),
];

#[test]
fn a_server_handler_reference_is_renamed_and_drawn_in_the_graph() {
    let dir = tmp("serve");
    let files = [
        ("echo.nrv", "class Echo {\n\n  fn reply(line: text) -> text { line }\n\n}\n"),
        ("main.nrv", "import echo\n\nclass Main {\n\n  fn main() needs Net { tcp_serve(port: 7000, handler: Echo.reply, limit: 0) }\n\n}\n"),
    ];
    for (p, c) in files {
        std::fs::write(dir.join(p), c).unwrap();
    }
    let d = dir.to_str().unwrap();
    let (_, v) = json(&["graph", d]);
    assert!(v["result"]["edges"].as_array().unwrap().iter().any(|e| e["from"] == "fn:Main.main" && e["kind"] == "calls" && e["to"] == "fn:Echo.reply"), "{v}");
    let (code, v) = json(&["rename", d, "Echo.reply", "answer"]);
    assert_eq!(code, 0, "{v}");
    assert!(std::fs::read_to_string(dir.join("main.nrv")).unwrap().contains("tcp_serve(port: 7000, handler: Echo.answer, limit: 0)"));
    let (code, v) = json(&["rename", d, "Echo", "Reply"]);
    assert_eq!(code, 0, "{v}");
    assert!(std::fs::read_to_string(dir.join("main.nrv")).unwrap().contains("Reply.answer"));
    let check = nerva(&["check", "--read-only", d]);
    assert!(check.status.success(), "{}", text(&check));
}

mod common;

#[test]
fn class_constructor_names_and_shorthand_arguments_follow_a_rename() {
    let dir = tmp("ctor");
    std::fs::create_dir_all(dir.join("usecase")).unwrap();
    std::fs::write(dir.join("nerva.toml"), "[project]\ntype = \"app\"\n").unwrap();
    std::fs::write(dir.join("item.nrv"), "class Item {\n\n  field label: text\n  field qty: integer\n  field note: text = \"\"\n\n}\n").unwrap();
    // `qty:` alone is written out as `qty: qty` by the first check
    std::fs::write(dir.join("shop.nrv"), "import item\n\nclass Shop {\n\n  fn make(label: text, qty: integer) -> Item { Item(label: label, qty: qty) }\n\n}\n").unwrap();
    let d = dir.to_str().unwrap();
    nerva(&["check", d]);
    let shop = dir.join("shop.nrv");
    assert!(std::fs::read_to_string(&shop).unwrap().contains("Item(label: label, qty: qty)"));
    let (code, v) = json(&["rename", d, "Item.qty", "count"]);
    assert_eq!(code, 0, "{v}");
    assert!(std::fs::read_to_string(&shop).unwrap().contains("Item(label: label, count: qty)"));
    assert!(std::fs::read_to_string(dir.join("item.nrv")).unwrap().contains("field count: integer"));
    let (code, v) = json(&["rename", d, "Shop.make#qty", "n"]);
    assert_eq!(code, 0, "{v}");
    let t = std::fs::read_to_string(&shop).unwrap();
    assert!(t.contains("fn make(label: text, n: integer)") && t.contains("Item(label: label, count: n)"), "{t}");
    assert!(nerva(&["check", "--read-only", d]).status.success());
}
