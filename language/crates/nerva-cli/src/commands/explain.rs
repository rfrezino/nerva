use crate::ir::{class_fields, signature};
use crate::load::user_files;
use crate::output::emit;
use nerva_check::graph::{build, callees, callers, impact};
use nerva_parser::{FnDecl, Item};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use super::Ctx;

/// A function found in the lowered program: `Class.fn` (an implementation's functions are bare there).
struct Found<'a> {
    full: String,
    file: &'a str,
    decl: &'a FnDecl,
    /// The graph node: `fn:Class.f`, or `impl:Class` for a class that satisfies a contract.
    node: String,
}

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, json, raw, prog, failed, diags, refs, .. } = c;
    let flag = |p: &str| args.iter().find_map(|a| a.strip_prefix(p).map(String::from));
    let positional = args.iter().skip(1).filter(|a| !a.starts_with("--")).nth(1).cloned();
    let Some(sym) = flag("--symbol=").or(positional) else {
        eprintln!("explain needs <path> <symbol> or --symbol=<name>");
        return 2;
    };
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let user = user_files(&prog);
    let g = build(&user);
    let mut fns: Vec<Found> = vec![];
    for f in &user.files {
        for i in &f.items {
            match i {
                Item::Fn(d) => fns.push(Found { full: d.name.clone(), file: &f.name, decl: d, node: format!("fn:{}", d.name) }),
                Item::Implementation(im) => fns.extend(im.fns.iter().map(|d| Found { full: format!("{}.{}", im.name, d.name), file: &f.name, decl: d, node: format!("impl:{}", im.name) })),
                _ => {}
            }
        }
    }
    let class = raw.files.iter().filter(|f| !f.external).find_map(|f| f.items.iter().find_map(|i| match i {
        Item::Class(c) if c.name == sym => Some((f.name.as_str(), c.pos)),
        _ => None,
    }));
    let own: Vec<&Found> = fns.iter().filter(|f| f.full == sym || (class.is_some() && f.full.starts_with(&format!("{sym}.")))).collect();
    let (kind, (file, pos)) = match (own.iter().find(|f| f.full == sym), class) {
        (Some(f), _) => ("function", (f.file, f.decl.pos)),
        (None, Some(c)) => ("class", c),
        (None, None) => return other(&sym, json, diags, &refs, args.iter().any(|a| a == "--refs")),
    };
    let class_of = |full: &str| full.split_once('.').map(|(c, _)| c.to_string());
    let nodes: BTreeSet<&str> = own.iter().map(|f| f.node.as_str()).collect();
    let join = |f: fn(&nerva_check::graph::Graph, &str) -> Vec<String>| -> Vec<String> { nodes.iter().flat_map(|n| f(&g, n)).filter(|n| kind == "function" || !n.starts_with(&format!("{sym}."))).collect::<BTreeSet<_>>().into_iter().collect() };
    // an implementation's functions are one graph node, so its changes are named by the class
    let changed = if kind == "function" && own[0].node.starts_with("fn:") { sym.clone() } else { class_of(&sym).unwrap_or_else(|| sym.clone()) };
    let tests: Vec<_> = user.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Test(t) = i { Some(t) } else { None }).collect();
    let entry = |t: &&nerva_parser::TestDecl| json!({"id": t.id(), "file": t.file, "line": t.pos.line});
    let want_class = if kind == "class" { Some(sym.clone()) } else { class_of(&sym) };
    let want_fn = if kind == "function" { sym.split_once('.').map(|(_, f)| f.to_string()) } else { None };
    let declared: Vec<Value> = tests.iter().filter(|t| t.target.is_some() && t.target == want_class && (want_fn.is_none() || t.func.is_none() || t.func == want_fn)).map(|t| entry(t)).collect();
    let reaching_ids = impact(&user, &g, std::slice::from_ref(&changed)).tests;
    let reaching: Vec<Value> = tests.iter().filter(|t| reaching_ids.contains(&t.id())).map(|t| entry(t)).collect();
    // covering: the declared tests that also reach the symbol (neither declared nor reaching contains the other)
    let covering: Vec<Value> = declared.iter().filter(|d| reaching_ids.contains(&d["id"].as_str().unwrap_or_default().to_string())).cloned().collect();
    let mut out = json!({
        "symbol": sym, "kind": kind, "file": file, "line": pos.line, "col": pos.col,
        "layer": nerva_check::layer_of(file), "module": nerva_check::module_of(file),
        "callers": join(callers), "callees": join(callees),
        "tests": {"declared": declared, "reaching": reaching, "covering": covering},
        "run": format!("nerva test <path> --affected --changed={changed}"),
    });
    // the fields a function assigns directly, from the reference table (RFC-035 D2.5); omitted when none
    let assigns = |full: &str| -> Vec<String> {
        let mut v: Vec<String> = refs.uses.iter().filter(|(_, s)| s.iter().any(|s| s.kind == "assign" && s.in_fn == full)).filter_map(|(k, _)| k.strip_prefix("field:").map(String::from)).collect();
        v.sort();
        v
    };
    if kind == "function" {
        out["signature"] = signature(own[0].decl);
        let a = assigns(&sym);
        if !a.is_empty() {
            out["assigns"] = json!(a);
        }
    } else {
        let usecase = raw.files.iter().flat_map(|f| &f.items).find_map(|i| match i {
            Item::Class(c) if c.name == sym && !c.kind.is_class() => Some(c),
            _ => None,
        });
        if let Some(c) = usecase {
            out["decl_kind"] = json!(c.kind.keyword());
            if c.description.is_some() || c.kind == nerva_parser::DeclKind::Usecase {
                out["description"] = json!(c.description.as_deref().map(nerva_parser::description_text).unwrap_or_default());
            }
        }
        out["functions"] = json!(own
            .iter()
            .map(|f| {
                let mut v = json!({"symbol": f.full, "signature": signature(f.decl)});
                if f.decl.is_override {
                    v["override"] = json!(true);
                }
                let a = assigns(&f.full);
                if !a.is_empty() {
                    v["assigns"] = json!(a);
                }
                v
            })
            .collect::<Vec<_>>());
        let fields: Vec<Value> = prog.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Record(r) = i { Some(r) } else { None }).filter(|r| r.name == sym && r.class.is_some()).flat_map(|r| class_fields(r)).collect();
        if !fields.is_empty() {
            out["fields"] = json!(fields);
        }
        let parent = prog.files.iter().flat_map(|f| &f.items).find_map(|i| if let Item::Record(r) = i { r.extends.clone().filter(|_| r.name == sym) } else { None });
        if let Some(p) = parent {
            out["extends"] = json!(p);
        }
    }
    let slot = prog.files.iter().flat_map(|f| &f.items).find_map(|i| if let Item::Class(c) = i { c.fills.clone().filter(|_| c.name == sym) } else { None });
    if let Some(id) = slot {
        out["fills"] = json!(id);
    }
    if args.iter().any(|a| a == "--refs") {
        let prefixes: &[&str] = if kind == "function" { &["fn:", "op:"] } else { &["class:", "impl:"] };
        let keys: Vec<String> = refs.resolve(&sym).into_iter().filter(|k| prefixes.iter().any(|p| k.starts_with(p))).collect();
        add_refs(&mut out, &refs, &keys, kind == "function");
    }
    show(json, diags, out)
}

fn show(json: bool, diags: Vec<nerva_diagnostics::Diagnostic>, out: Value) -> i32 {
    if json {
        emit(true, diags, Some(out));
    } else {
        emit(false, diags, None);
        print_text(&out);
        for r in out["references"].as_array().into_iter().flatten() {
            let who = r["in"].as_str().filter(|w| !w.is_empty()).map(|w| format!("  {w}")).unwrap_or_default();
            println!("{}:{}:{}: {}{who}", r["file"].as_str().unwrap_or_default(), r["line"], r["col"], r["kind"].as_str().unwrap_or_default());
        }
    }
    0
}

/// `--refs`: every site the checker recorded for the symbol (declaration included), straight from the table.
fn add_refs(out: &mut Value, refs: &nerva_check::Refs, keys: &[String], function: bool) {
    let mut sites: Vec<nerva_check::Site> = keys.iter().flat_map(|k| refs.sites(k)).collect();
    sites.sort_by(|a, b| (&a.file, a.line, a.col, a.len).cmp(&(&b.file, b.line, b.col, b.len)));
    sites.dedup_by(|a, b| (&a.file, a.line, a.col, a.len) == (&b.file, b.line, b.col, b.len));
    out["declared"] = json!({"file": out["file"], "line": out["line"], "col": out["col"]});
    out["references"] = json!(sites);
    if function && !refs.unresolved_handlers.is_empty() {
        out["unresolved_handlers"] = json!(refs.unresolved_handlers);
    }
}

/// Records, contracts, newtypes, implementations, applications, fields, operations and locals: not functions
/// or classes of the call graph, so only the declaration and (with `--refs`) the references are shown.
fn other(sym: &str, json: bool, diags: Vec<nerva_diagnostics::Diagnostic>, refs: &nerva_check::Refs, with_refs: bool) -> i32 {
    let keys: Vec<String> = refs.resolve(sym).into_iter().filter(|k| !refs.decls[k].external).collect();
    let [key] = &keys[..] else {
        if keys.is_empty() {
            eprintln!("no function or class named {sym} (try a record, contract, Class.fn, Contract.op, Record.field or Class.fn#local)");
        } else {
            eprintln!("{sym} names {} declarations: {}", keys.len(), keys.join(", "));
        }
        return 1;
    };
    let d = &refs.decls[key];
    let at = &d.sites[0];
    let mut out = json!({
        "symbol": sym, "kind": d.kind, "file": at.file, "line": at.line, "col": at.col,
        "layer": nerva_check::layer_of(&at.file), "module": nerva_check::module_of(&at.file),
        "callers": [], "callees": [],
        "tests": {"declared": [], "reaching": [], "covering": []},
        "run": format!("nerva explain <path> {sym} --refs"),
    });
    if with_refs {
        add_refs(&mut out, refs, &keys, false);
    }
    show(json, diags, out)
}

fn print_text(v: &Value) {
    let list = |k: &str| v[k].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    let private = |s: &Value| match s["visibility"].as_str() {
        Some(v @ ("private" | "protected")) => format!("{v} "),
        _ => String::new(),
    };
    let sig = |s: &Value| {
        let ps: Vec<String> = s["params"].as_array().unwrap().iter().map(|p| format!("{}: {}", p["name"].as_str().unwrap(), p["type"].as_str().unwrap())).collect();
        let ret = s["returns"].as_str().map(|r| format!(" -> {r}")).unwrap_or_default();
        let needs = s["needs"].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>();
        format!("({}){ret}{}", ps.join(", "), if needs.is_empty() { String::new() } else { format!(" needs {}", needs.join(", ")) })
    };
    println!("{} ({}) {}:{}:{}  {}module {}", v["symbol"].as_str().unwrap(), v["kind"].as_str().unwrap(), v["file"].as_str().unwrap(), v["line"], v["col"], v["layer"].as_str().map(|l| format!("layer {l}, ")).unwrap_or_default(), v["module"].as_str().unwrap());
    match (v["decl_kind"].as_str(), v["description"].as_str()) {
        (Some(k), Some(d)) => println!("  {k}: {}", d.replace('\n', "\n    ")),
        (Some(k), None) => println!("  {k}"),
        _ => {}
    }
    if v["kind"] == "function" {
        println!("  signature: {}{}", private(&v["signature"]), sig(&v["signature"]));
    }
    if let Some(p) = v["extends"].as_str() {
        println!("  extends {p}");
    }
    if let Some(id) = v["fills"].as_str() {
        println!("  fills blueprint slot {id}");
    }
    for f in v["fields"].as_array().into_iter().flatten() {
        let vis = match f["visibility"].as_str() {
            Some("public") | None => String::new(),
            Some(v) => format!("{v} "),
        };
        let ro = if f["readonly"] == true { "readonly " } else { "" };
        println!("  {vis}{ro}field {}: {}", f["name"].as_str().unwrap(), f["type"].as_str().unwrap());
    }
    for f in v["functions"].as_array().into_iter().flatten() {
        let ov = if f["override"] == true { "override " } else { "" };
        println!("  {}{ov}fn {} {}", private(&f["signature"]), f["symbol"].as_str().unwrap(), sig(&f["signature"]));
        if let Some(a) = f["assigns"].as_array() {
            println!("    assigns: {}", a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "));
        }
    }
    if let Some(a) = v["assigns"].as_array() {
        println!("  assigns: {}", a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "));
    }
    println!("  callers: {}", list("callers"));
    println!("  callees: {}", list("callees"));
    for k in ["declared", "reaching", "covering"] {
        let ts = v["tests"][k].as_array().unwrap();
        println!("  tests {k} ({}):", ts.len());
        ts.iter().for_each(|t| println!("    {} ({}:{})", t["id"].as_str().unwrap(), t["file"].as_str().unwrap(), t["line"]));
    }
    println!("  run: {}", v["run"].as_str().unwrap());
}
