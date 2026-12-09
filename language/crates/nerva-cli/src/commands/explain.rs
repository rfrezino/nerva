use crate::ir::signature;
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
    let Ctx { args, json, raw, prog, failed, diags, .. } = c;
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
        (None, None) => {
            eprintln!("no function or class named {sym} (use nerva inspect for records and contracts)");
            return 1;
        }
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
    if kind == "function" {
        out["signature"] = signature(own[0].decl);
    } else {
        out["functions"] = json!(own.iter().map(|f| json!({"symbol": f.full, "signature": signature(f.decl)})).collect::<Vec<_>>());
    }
    if json {
        emit(true, diags, Some(out));
    } else {
        emit(false, diags, None);
        print_text(&out);
    }
    0
}

fn print_text(v: &Value) {
    let list = |k: &str| v[k].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    let private = |s: &Value| if s["visibility"] == "private" { "private " } else { "" };
    let sig = |s: &Value| {
        let ps: Vec<String> = s["params"].as_array().unwrap().iter().map(|p| format!("{}: {}", p["name"].as_str().unwrap(), p["type"].as_str().unwrap())).collect();
        let ret = s["returns"].as_str().map(|r| format!(" -> {r}")).unwrap_or_default();
        let needs = s["needs"].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>();
        format!("({}){ret}{}", ps.join(", "), if needs.is_empty() { String::new() } else { format!(" needs {}", needs.join(", ")) })
    };
    println!("{} ({}) {}:{}:{}  {}module {}", v["symbol"].as_str().unwrap(), v["kind"].as_str().unwrap(), v["file"].as_str().unwrap(), v["line"], v["col"], v["layer"].as_str().map(|l| format!("layer {l}, ")).unwrap_or_default(), v["module"].as_str().unwrap());
    if v["kind"] == "function" {
        println!("  signature: {}{}", private(&v["signature"]), sig(&v["signature"]));
    }
    for f in v["functions"].as_array().into_iter().flatten() {
        println!("  {}fn {} {}", private(&f["signature"]), f["symbol"].as_str().unwrap(), sig(&f["signature"]));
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
