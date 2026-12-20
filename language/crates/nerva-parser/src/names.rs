//! Named arguments (RFC-054): a call of two or more arguments writes each argument's parameter name, `f(x: a, y: b)`, so a changed
//! parameter list breaks loudly and a reorder breaks nothing. `resolve` runs on the whole program once it is parsed: it gives a
//! positional call its names (the canonical form, which `nerva check` writes back), and checks and reorders a named one into parameter order.
//! Shortcut: a callee found by name only (a local value's method is matched by method name when one class declares it); a callee that
//! cannot be resolved keeps its arguments as written, for the checker to report.
use crate::ast::*;
use nerva_diagnostics::Diagnostic;
use std::collections::HashMap;

/// Parameter names of the built-ins a program calls by bare name (those with two or more parameters).
const BUILTINS: &[(&str, &[&str])] = &[
    ("read_lines", &["path", "offset", "count"]),
    ("write_file", &["path", "text"]),
    ("contains", &["items", "item"]),
    ("column", &["items", "index"]),
    ("config_load", &["sources", "schema"]),
    ("state_get", &["key", "default"]),
    ("state_set", &["key", "value"]),
    ("env_or", &["name", "default"]),
    ("http_serve", &["port", "handler", "limit"]),
    ("tcp_serve", &["port", "handler", "limit"]),
    ("append", &["items", "item"]),
    ("concat", &["first", "second"]),
    ("get", &["items", "index"]),
    ("slice", &["items", "start", "len"]),
    ("map", &["items", "f"]),
    ("filter", &["items", "f"]),
    ("all", &["items", "f"]),
    ("any", &["items", "f"]),
    ("fold", &["items", "init", "f"]),
    ("bit_and", &["a", "b"]),
    ("bit_or", &["a", "b"]),
    ("bit_xor", &["a", "b"]),
    ("shift_left", &["value", "bits"]),
    ("shift_right", &["value", "bits"]),
    ("div", &["a", "b"]),
    ("rem", &["a", "b"]),
    ("random_int", &["low", "high"]),
    ("min", &["a", "b"]),
    ("max", &["a", "b"]),
];

#[derive(Default)]
struct Table {
    calls: HashMap<String, Vec<String>>,
    /// Instance methods by name (`obj.f(x)`): the parameters after `self`, or None when two classes disagree.
    methods: HashMap<String, Option<Vec<String>>>,
}

fn names_of(params: &[Param]) -> Vec<String> {
    params.iter().map(|p| p.name.clone()).collect()
}

fn table(files: &[SourceFile]) -> Table {
    let mut t = Table::default();
    let mut classes: HashMap<&str, (Option<&str>, Vec<String>)> = HashMap::new();
    for (n, p) in BUILTINS {
        t.calls.insert(n.to_string(), p.iter().map(|s| s.to_string()).collect());
    }
    for f in files {
        for item in &f.items {
            match item {
                Item::Fn(d) => {
                    t.calls.insert(d.name.clone(), names_of(&d.params));
                }
                Item::Record(r) => {
                    t.calls.insert(r.name.clone(), names_of(&r.fields));
                }
                Item::Contract(c) => {
                    for op in &c.ops {
                        t.calls.insert(format!("{}.{}", c.name, op.name), names_of(&op.params));
                    }
                }
                Item::Class(c) => {
                    let own = c.members.iter().filter_map(|m| if let Member::Field(f) = m { f.init.is_none().then(|| f.name.clone()) } else { None }).collect();
                    classes.insert(&c.name, (c.extends.as_deref(), own));
                    for m in &c.members {
                        let Member::Fn(d) = m else { continue };
                        let names = names_of(&d.params);
                        t.calls.insert(format!("{}.{}", c.name, d.name), names.clone());
                        if names.first().is_some_and(|n| n == "self") {
                            let rest = names[1..].to_vec();
                            t.methods.entry(d.name.clone()).and_modify(|m| if m.as_ref() != Some(&rest) { *m = None }).or_insert(Some(rest));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // a class is built from the fields without an initialiser, ancestors first (the checker's `construct`)
    for name in classes.keys() {
        let (mut chain, mut cur) = (vec![], Some(*name));
        while let Some(c) = cur.filter(|c| !chain.contains(c)) {
            chain.push(c);
            cur = classes.get(c).and_then(|(p, _)| *p);
        }
        let params: Vec<String> = chain.iter().rev().flat_map(|c| classes.get(c).map(|(_, f)| f.clone()).unwrap_or_default()).collect();
        if !params.is_empty() {
            t.calls.insert(name.to_string(), params);
        }
    }
    t
}

/// Names the arguments of each call of the own files, in parameter order. Returns the errors of named calls (E0635 to E0637).
pub fn resolve(files: &mut [SourceFile]) -> Vec<Diagnostic> {
    let t = table(files);
    let mut diags = vec![];
    for f in files.iter_mut().filter(|f| !f.external) {
        let name = f.name.clone();
        let mut each = |e: &mut Expr| call(&t, &name, e, &mut diags);
        for item in &mut f.items {
            items(item, &mut each);
        }
    }
    diags
}

fn call(t: &Table, file: &str, e: &mut Expr, diags: &mut Vec<Diagnostic>) {
    let pos = e.pos;
    let (key, args, names, method) = match &mut e.kind {
        ExprKind::Call { callee, args, names, .. } | ExprKind::Spawn { callee, args, names, .. } => (callee.clone(), args, names, false),
        ExprKind::MethodCall { name, args, names, .. } => (name.clone(), args, names, true),
        _ => return,
    };
    let params = if method {
        t.methods.get(&key).cloned().flatten()
    } else {
        t.calls.get(&key).cloned().or_else(|| key.split_once('.').and_then(|(_, m)| if key.matches('.').count() == 1 { t.methods.get(m).cloned().flatten() } else { None }))
    };
    let Some(params) = params else { return };
    if names.is_empty() {
        if args.len() >= 2 && params.len() == args.len() {
            *names = params;
        }
        return;
    }
    let err = |code: &str, msg: String| Diagnostic::error(code, file, pos.line, pos.col, msg).symbol(&key).fix(format!("`{key}` takes ({})", params.join(", ")));
    if let Some(bad) = names.iter().find(|n| !params.contains(n)) {
        diags.push(err("E0635", format!("`{key}` has no parameter `{bad}`")));
        return;
    }
    if let Some(dup) = names.iter().enumerate().find(|(i, n)| names[..*i].contains(n)).map(|(_, n)| n.clone()) {
        diags.push(err("E0636", format!("the argument `{dup}` is written twice in a call of `{key}`")));
        return;
    }
    if names.len() != params.len() {
        let missing: Vec<&String> = params.iter().filter(|p| !names.contains(p)).collect();
        diags.push(err("E0637", format!("a call of `{key}` is missing: {}", missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))));
        return;
    }
    let mut order: Vec<usize> = params.iter().map(|p| names.iter().position(|n| n == p).unwrap_or(0)).collect();
    let mut taken: Vec<Option<Expr>> = std::mem::take(args).into_iter().map(Some).collect();
    *args = order.drain(..).filter_map(|i| taken[i].take()).collect();
    *names = params;
}

fn items(item: &mut Item, f: &mut dyn FnMut(&mut Expr)) {
    match item {
        Item::Fn(d) => block(&mut d.body, f),
        Item::Test(t) => block(&mut t.body, f),
        Item::TestFor(t) => {
            if let Some(s) = &mut t.setup {
                block(s, f);
            }
            for x in &mut t.tests {
                test(x, f);
            }
        }
        Item::Class(c) => {
            for m in &mut c.members {
                match m {
                    Member::Fn(d) => block(&mut d.body, f),
                    Member::Test(t) => test(t, f),
                    Member::Field(fd) => {
                        if let Some(e) = &mut fd.init {
                            expr(e, f);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn test(t: &mut TestDecl, f: &mut dyn FnMut(&mut Expr)) {
    block(&mut t.body, f);
    if let Some(e) = &mut t.each {
        e.rows.iter_mut().flatten().for_each(|x| expr(x, f));
    }
}

fn block(b: &mut Block, f: &mut dyn FnMut(&mut Expr)) {
    for s in &mut b.stmts {
        match s {
            Stmt::Let { value, .. } => expr(value, f),
            Stmt::Expr { expr: e } | Stmt::Assert { expr: e, .. } => expr(e, f),
            Stmt::Assign { target, value, .. } => {
                expr(target, f);
                expr(value, f);
            }
            Stmt::Bind { args, .. } => args.iter_mut().for_each(|a| expr(a, f)),
            Stmt::For { iter, body, .. } => {
                expr(iter, f);
                block(body, f);
            }
            Stmt::Continue { .. } | Stmt::Break { .. } => {}
            Stmt::Defer { body, .. } => block(body, f),
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    expr(v, f);
                }
            }
            Stmt::When { cond, then, .. } => {
                expr(cond, f);
                block(then, f);
            }
        }
    }
    if let Some(t) = &mut b.tail {
        expr(t, f);
    }
}

fn expr(e: &mut Expr, f: &mut dyn FnMut(&mut Expr)) {
    f(e);
    match &mut e.kind {
        ExprKind::Unit | ExprKind::Int { .. } | ExprKind::Dec { .. } | ExprKind::Str { .. } | ExprKind::Bool { .. } | ExprKind::Var { .. } => {}
        ExprKind::Call { args, .. } | ExprKind::Spawn { args, .. } | ExprKind::List { items: args } | ExprKind::Dict { items: args } => args.iter_mut().for_each(|a| expr(a, f)),
        ExprKind::Update { base, fields, .. } => {
            expr(base, f);
            fields.iter_mut().for_each(|x| expr(&mut x.value, f));
        }
        ExprKind::MethodCall { recv, args, .. } => {
            expr(recv, f);
            args.iter_mut().for_each(|a| expr(a, f));
        }
        ExprKind::Scope { body } | ExprKind::Block { body } => block(body, f),
        ExprKind::With { lock, body, .. } => {
            expr(lock, f);
            block(body, f);
        }
        ExprKind::Binary { left, right, .. } => {
            expr(left, f);
            expr(right, f);
        }
        ExprKind::If { cond, then, els } => {
            expr(cond, f);
            block(then, f);
            block(els, f);
        }
        ExprKind::Match { scrutinee, arms } => {
            expr(scrutinee, f);
            arms.iter_mut().for_each(|a| expr(&mut a.body, f));
        }
        ExprKind::Try { operand } | ExprKind::Neg { operand } | ExprKind::Not { operand } | ExprKind::Field { operand, .. } => expr(operand, f),
    }
}
