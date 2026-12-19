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
        let ExprKind::Call { callee, args, .. } = &e.kind else { return };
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
    let Ctx { args, json, prog, failed, diags, .. } = c;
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
    if args.iter().any(|a| a == "--format=openapi") {
        println!("{}", serde_json::to_string_pretty(&openapi(&found, &fns)).unwrap_or_default());
    } else if json {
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

/// OpenAPI 3.0 from the rows: paths, methods, path parameters (integer or text), the bearer token, a JSON body (an object, or text
/// when the handler takes raw text) and the success status. Shortcut: response schemas are not described, a handler's result has
/// no schema yet; upgrade when handlers return typed records.
fn openapi(found: &[Value], fns: &HashMap<&str, &FnDecl>) -> Value {
    let mut paths = serde_json::Map::new();
    for r in found {
        let handler = r["handler"].as_str().unwrap_or_default();
        let decl = fns.get(handler);
        let mut params = vec![];
        let mut body = None;
        let mut secured = false;
        for t in r["takes"].as_array().into_iter().flatten() {
            let name = t["name"].as_str().unwrap_or_default();
            let ty = decl.and_then(|d| d.params.iter().find(|p| p.name == name)).map(|p| p.ty.name.as_str()).unwrap_or("text");
            match t["from"].as_str() {
                Some("path") => params.push(json!({"name": name, "in": "path", "required": true, "schema": {"type": if ty == "integer" { "integer" } else { "string" }}})),
                Some("token") => secured = true,
                _ => body = Some(json!({"required": true, "content": {"application/json": {"schema": if ty == "text" { json!({"type": "string"}) } else { json!({"title": ty}) }}}})),
            }
        }
        let status = r["status"].as_i64().unwrap_or(200).to_string();
        let mut op = json!({"summary": r["description"], "operationId": format!("{}_{}", r["method"].as_str().unwrap_or_default().to_lowercase(), handler.replace('.', "_")), "parameters": params, "responses": {status: {"description": "Success"}, "422": {"description": "A path value or the body does not fit"}}});
        if let Some(b) = body {
            op["requestBody"] = b;
        }
        if secured {
            op["security"] = json!([{"bearer": []}]);
        }
        let path: String = r["path"].as_str().unwrap_or_default().split('/').map(|s| match s.strip_prefix(':') {
            Some(n) => format!("{{{}}}", n.split('(').next().unwrap_or(n)),
            None => s.to_string(),
        }).collect::<Vec<_>>().join("/");
        let entry = paths.entry(path).or_insert_with(|| json!({}));
        entry[r["method"].as_str().unwrap_or_default().to_lowercase()] = op;
    }
    json!({"openapi": "3.0.3", "info": {"title": "API", "version": "0"}, "paths": paths, "components": {"securitySchemes": {"bearer": {"type": "http", "scheme": "bearer"}}}})
}
