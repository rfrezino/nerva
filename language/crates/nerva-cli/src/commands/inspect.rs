use crate::ir::ir;
use crate::output::emit;
use serde_json::{json, Value};
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, json, prog, failed, diags, .. } = c;
    let flag = |p: &str| args.iter().find_map(|a| a.strip_prefix(p).map(String::from));
    let positional = args.iter().skip(1).filter(|a| !a.starts_with("--")).nth(1).cloned();
    let Some(sym) = flag("--symbol=").or(positional) else {
        eprintln!("inspect needs <path> <symbol> or --symbol=<name>");
        return 2;
    };
    let sym = &sym;
    let user = prog.files.iter().filter(|f| !f.external).collect::<Vec<_>>();
    let found: Vec<Value> = ir(&user)["modules"].as_array().unwrap().iter().flat_map(|m| {
        let class = m["classes"].as_array().unwrap().iter().filter(|c| c["name"] == sym.as_str()).map(|c| {
            let prefix = format!("{sym}.");
            let own = m["declarations"].as_array().unwrap().iter();
            let mut fns: Vec<&Value> = own.clone().filter(|d| d["name"].as_str().is_some_and(|n| n.starts_with(&prefix))).collect();
            // a class that satisfies a contract is lowered to an implementation: its functions live there
            if let Some(imp) = own.clone().find(|d| d["kind"] == "implementation" && d["name"] == sym.as_str()) {
                fns = imp["fns"].as_array().unwrap().iter().collect();
            }
            json!({"module": m["module"], "layer": m["layer"], "class": c, "functions": fns})
        });
        let decls = m["declarations"].as_array().unwrap().iter().filter(|d| d["name"] == sym.as_str() && d["kind"] != "implementation").map(|d| json!({"module": m["module"], "layer": m["layer"], "declaration": d}));
        class.chain(decls).collect::<Vec<_>>()
    }).collect();
    if found.is_empty() {
        eprintln!("no symbol named {sym}");
        return 1;
    }
    emit(json, diags, (!failed).then(|| json!(found)));
    failed as i32
}
