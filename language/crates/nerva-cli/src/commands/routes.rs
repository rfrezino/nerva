//! `nerva routes <path>`: the routes of a project read from its `RouteOps` rows (std.route), one entry each:
//! method, path, status, handler with its signature, and what each handler parameter is bound to. Read-only.
use super::Ctx;
use crate::ir::signature;
use crate::load::user_files;
use crate::output::emit;
use nerva_parser::{walk_fn, Expr, ExprKind, FnDecl, Item, Pos, Visit};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Default)]
struct Rows {
    rows: Vec<(Pos, String, Vec<Expr>)>,
    status: HashMap<(u32, u32), i64>,
}

impl Visit for Rows {
    fn expr(&mut self, e: &Expr) {
        let ExprKind::Call { callee, args } = &e.kind else { return };
        match callee.as_str() {
            "RouteOps.created" | "RouteOps.no_content" => {
                if let Some(inner) = args.first() {
                    self.status.insert((inner.pos.line, inner.pos.col), if callee == "RouteOps.created" { 201 } else { 204 });
                }
            }
            "RouteOps.get" | "RouteOps.post" | "RouteOps.put" | "RouteOps.patch" | "RouteOps.delete" => self.rows.push((e.pos, callee.trim_start_matches("RouteOps.").to_uppercase(), args.clone())),
            _ => {}
        }
    }
}

fn lit(e: Option<&Expr>) -> String {
    match e.map(|e| &e.kind) {
        Some(ExprKind::Str { value }) => value.clone(),
        _ => String::new(),
    }
}

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { json, prog, failed, diags, .. } = c;
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let user = user_files(&prog);
    let fns: HashMap<&str, &FnDecl> = user.files.iter().flat_map(|u| &u.items).filter_map(|i| if let Item::Fn(d) = i { Some((d.name.as_str(), d)) } else { None }).collect();
    let mut v = Rows::default();
    fns.values().for_each(|d| walk_fn(&mut v, d));
    let mut found: Vec<Value> = vec![];
    for (pos, method, args) in &v.rows {
        let path = lit(args.first());
        let handler = match args.get(1).map(|a| &a.kind) {
            Some(ExprKind::Var { name }) => name.clone(),
            _ => String::new(),
        };
        let decl = fns.get(handler.as_str());
        let sig = decl.map(|d| signature(d));
        let in_path: Vec<&str> = path.split('/').filter_map(|s| s.strip_prefix(':')).map(|n| n.split('(').next().unwrap_or(n)).collect();
        let binds: Vec<Value> = decl.map(|d| d.params.iter().map(|p| json!({"name": p.name, "from": if in_path.contains(&p.name.as_str()) { "path" } else if p.ty.name == "Token" { "token" } else { "body" }})).collect()).unwrap_or_default();
        let status = v.status.get(&(pos.line, pos.col)).copied().unwrap_or(200);
        found.push(json!({"method": method, "path": path, "status": status, "handler": handler, "description": lit(args.get(2)), "takes": binds, "gives": sig.as_ref().map(|s| s["returns"].clone())}));
    }
    found.sort_by(|a, b| (a["path"].as_str(), a["method"].as_str()).cmp(&(b["path"].as_str(), b["method"].as_str())));
    if json {
        emit(true, diags, Some(json!({"routes": found})));
    } else {
        emit(false, diags, None);
        if found.is_empty() {
            println!("no routes");
        }
        for r in &found {
            let from = |k: &str| r["takes"].as_array().into_iter().flatten().filter(|t| t["from"] == k).map(|t| t["name"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>().join(", ");
            let mut line = format!("{:<6} {}  {}  {}", r["method"].as_str().unwrap(), r["path"].as_str().unwrap(), r["status"], r["handler"].as_str().unwrap());
            for (k, label) in [("token", "token"), ("body", "body")] {
                let s = from(k);
                if !s.is_empty() {
                    line += &format!("  {label}: {s}");
                }
            }
            println!("{line}");
            if !r["description"].as_str().unwrap_or_default().is_empty() {
                println!("       {}", r["description"].as_str().unwrap());
            }
        }
    }
    0
}
