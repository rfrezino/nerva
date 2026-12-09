//! Structural limits (RFC-023). Metrics are warnings with fixed thresholds; module import cycles
//! are errors. shortcut: thresholds are constants, not configurable; shadowed names are not tracked.
use crate::module_of;
use nerva_diagnostics::Diagnostic;
use nerva_parser::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const MAX_NESTING: usize = 3;
const MAX_STATEMENTS: usize = 40;
const MAX_PARAMS: usize = 5;
const MAX_CYCLOMATIC: usize = 10;

type Fe<'a> = &'a mut dyn FnMut(&Expr);
type Fs<'a> = &'a mut dyn FnMut(&Stmt);

fn visit_block(b: &Block, fe: Fe, fs: Fs) {
    for s in &b.stmts {
        fs(s);
        match s {
            Stmt::Let { value, .. } => visit_expr(value, fe, fs),
            Stmt::Expr { expr } | Stmt::Assert { expr, .. } => visit_expr(expr, fe, fs),
            Stmt::Bind { args, .. } => args.iter().for_each(|a| visit_expr(a, fe, fs)),
            Stmt::For { iter, body, .. } => {
                visit_expr(iter, fe, fs);
                visit_block(body, fe, fs);
            }
        }
    }
    if let Some(t) = &b.tail {
        visit_expr(t, fe, fs);
    }
}

fn visit_expr(e: &Expr, fe: Fe, fs: Fs) {
    fe(e);
    match &e.kind {
        ExprKind::Call { args, .. } | ExprKind::Spawn { args, .. } => args.iter().for_each(|a| visit_expr(a, fe, fs)),
        ExprKind::Scope { body } => visit_block(body, fe, fs),
        ExprKind::With { lock, body, .. } => {
            visit_expr(lock, fe, fs);
            visit_block(body, fe, fs);
        }
        ExprKind::Binary { left, right, .. } => {
            visit_expr(left, fe, fs);
            visit_expr(right, fe, fs);
        }
        ExprKind::If { cond, then, els } => {
            visit_expr(cond, fe, fs);
            visit_block(then, fe, fs);
            visit_block(els, fe, fs);
        }
        ExprKind::Match { scrutinee, arms } => {
            visit_expr(scrutinee, fe, fs);
            arms.iter().for_each(|a| visit_expr(&a.body, fe, fs));
        }
        ExprKind::Try { operand } | ExprKind::Neg { operand } | ExprKind::Not { operand } | ExprKind::Field { operand, .. } => visit_expr(operand, fe, fs),
        _ => {}
    }
}

fn depth_block(b: &Block) -> usize {
    let mut m = b.tail.as_ref().map_or(0, |t| depth_expr(t));
    for s in &b.stmts {
        m = m.max(match s {
            Stmt::Let { value, .. } => depth_expr(value),
            Stmt::Expr { expr } | Stmt::Assert { expr, .. } => depth_expr(expr),
            Stmt::For { iter, body, .. } => depth_expr(iter).max(1 + depth_block(body)),
            Stmt::Bind { .. } => 0,
        });
    }
    m
}

fn depth_expr(e: &Expr) -> usize {
    match &e.kind {
        ExprKind::If { cond, then, els } => depth_expr(cond).max(1 + depth_block(then)).max(1 + depth_block(els)),
        ExprKind::Match { scrutinee, arms } => depth_expr(scrutinee).max(1 + arms.iter().map(|a| depth_expr(&a.body)).max().unwrap_or(0)),
        ExprKind::Call { args, .. } | ExprKind::Spawn { args, .. } => args.iter().map(depth_expr).max().unwrap_or(0),
        ExprKind::Scope { body } | ExprKind::With { body, .. } => 1 + depth_block(body),
        ExprKind::Binary { left, right, .. } => depth_expr(left).max(depth_expr(right)),
        ExprKind::Try { operand } | ExprKind::Neg { operand } | ExprKind::Not { operand } | ExprKind::Field { operand, .. } => depth_expr(operand),
        _ => 0,
    }
}

struct Metrics {
    statements: usize,
    cyclomatic: usize,
    lets: Vec<(String, Pos)>,
    used: HashSet<String>,
}

fn metrics(b: &Block) -> Metrics {
    let (mut stmts, mut cyclomatic) = (0usize, 1usize);
    let (mut lets, mut used) = (vec![], HashSet::new());
    let mut fs_closure = |s: &Stmt| {
        stmts += 1;
        match s {
            Stmt::Let { name, pos, .. } => lets.push((name.clone(), *pos)),
            Stmt::For { .. } => cyclomatic += 1,
            _ => {}
        }
    };
    let mut branches = 0usize;
    let mut fe_closure = |e: &Expr| match &e.kind {
        ExprKind::Var { name } => {
            used.insert(name.split('.').next().unwrap_or("").to_string());
        }
        ExprKind::If { .. } | ExprKind::Try { .. } | ExprKind::Binary { op: BinOp::And | BinOp::Or, .. } => branches += 1,
        ExprKind::Match { arms, .. } => branches += arms.len().saturating_sub(1),
        _ => {}
    };
    visit_block(b, &mut fe_closure, &mut fs_closure);
    // nested blocks' tail expressions are not counted separately; statements plus one tail is the approximation
    Metrics { statements: stmts + 1, cyclomatic: cyclomatic + branches, lets, used }
}

fn check_fn(f: &FnDecl, file: &str, out: &mut Vec<Diagnostic>) {
    let w = |code: &str, msg: String| Diagnostic::warning(code, file, f.pos.line, f.pos.col, msg).symbol(&f.name).fix("extract smaller functions");
    let depth = depth_block(&f.body);
    if depth > MAX_NESTING {
        out.push(w("W0701", format!("nesting depth {depth} exceeds {MAX_NESTING}")));
    }
    if f.params.len() > MAX_PARAMS {
        out.push(w("W0703", format!("{} parameters exceed {MAX_PARAMS}", f.params.len())));
    }
    let m = metrics(&f.body);
    if m.statements > MAX_STATEMENTS {
        out.push(w("W0702", format!("{} statements exceed {MAX_STATEMENTS}", m.statements)));
    }
    if m.cyclomatic > MAX_CYCLOMATIC {
        out.push(w("W0704", format!("cyclomatic complexity {} exceeds {MAX_CYCLOMATIC}", m.cyclomatic)));
    }
    for (name, pos) in &m.lets {
        if !name.starts_with('_') && !m.used.contains(name) {
            out.push(Diagnostic::warning("W0705", file, pos.line, pos.col, format!("`{name}` is never used")).symbol(name).fix("remove it or prefix with `_`"));
        }
    }
}

fn type_refs(t: &TypeRef, refs: &mut HashSet<String>) {
    refs.insert(t.name.clone());
    t.args.iter().for_each(|a| type_refs(a, refs));
}

/// Every identifier a file mentions, for unused-import detection.
fn file_refs(f: &SourceFile) -> HashSet<String> {
    let mut refs: HashSet<String> = HashSet::new();
    let mut block_refs = |b: &Block, refs: &mut HashSet<String>| {
        let mut found: Vec<String> = vec![];
        let mut stmt_found: Vec<String> = vec![];
        visit_block(
            b,
            &mut |e: &Expr| match &e.kind {
                ExprKind::Call { callee, .. } | ExprKind::Spawn { callee, .. } => found.push(callee.split('.').next().unwrap_or("").into()),
                ExprKind::Var { name } => found.push(name.split('.').next().unwrap_or("").into()),
                _ => {}
            },
            &mut |s: &Stmt| {
                if let Stmt::Bind { cap, provider, .. } = s {
                    stmt_found.push(cap.clone());
                    stmt_found.push(provider.clone());
                }
            },
        );
        refs.extend(found);
        refs.extend(stmt_found);
    };
    let fn_refs = |d: &FnDecl, refs: &mut HashSet<String>, br: &mut dyn FnMut(&Block, &mut HashSet<String>)| {
        d.params.iter().for_each(|p| type_refs(&p.ty, refs));
        if let Some(r) = &d.ret {
            type_refs(r, refs);
        }
        d.needs.iter().for_each(|n| {
            refs.insert(n.name.clone());
        });
        br(&d.body, refs);
    };
    for item in &f.items {
        match item {
            Item::Fn(d) => fn_refs(d, &mut refs, &mut block_refs),
            Item::Test(t) => block_refs(&t.body, &mut refs),
            Item::Type(t) => type_refs(&t.inner, &mut refs),
            Item::Record(r) => r.fields.iter().for_each(|p| type_refs(&p.ty, &mut refs)),
            Item::Contract(c) => c.ops.iter().for_each(|o| {
                o.params.iter().for_each(|p| type_refs(&p.ty, &mut refs));
                if let Some(r) = &o.ret {
                    type_refs(r, &mut refs);
                }
            }),
            Item::Implementation(i) => {
                i.contracts.iter().for_each(|c| {
                    refs.insert(c.name.clone());
                });
                i.fns.iter().for_each(|d| fn_refs(d, &mut refs, &mut block_refs));
            }
            Item::Application(a) => {
                for b in &a.binds {
                    refs.insert(b.contract.clone());
                    refs.insert(b.implementation.clone());
                }
                if let Some(s) = &a.start {
                    refs.insert(s.name.clone());
                }
            }
            Item::Import(_) | Item::Class(_) | Item::TestFor(_) => {}
        }
    }
    refs
}

fn defined_names(f: &SourceFile) -> Vec<String> {
    f.items
        .iter()
        .filter_map(|i| match i {
            // a qualified function `Class.fn` stands for its class
            Item::Fn(d) => Some(d.name.split('.').next().unwrap_or(&d.name).to_string()),
            Item::Type(t) => Some(t.name.clone()),
            Item::Record(r) => Some(r.name.clone()),
            Item::Contract(c) => Some(c.name.clone()),
            Item::Implementation(m) => Some(m.name.clone()),
            _ => None,
        })
        .collect()
}

/// Import cycles between modules are errors (RFC-023); reported once, at the first module of the cycle.
fn import_cycles(p: &Program, out: &mut Vec<Diagnostic>) {
    let mut graph: BTreeMap<String, Vec<(String, Pos, String)>> = BTreeMap::new();
    let modules: BTreeSet<String> = p.files.iter().map(|f| module_of(&f.name)).collect();
    for f in &p.files {
        let me = module_of(&f.name);
        for i in &f.items {
            if let Item::Import(im) = i {
                if modules.contains(&im.path) {
                    graph.entry(me.clone()).or_default().push((im.path.clone(), im.pos, f.name.clone()));
                }
            }
        }
    }
    let mut reported: HashSet<String> = HashSet::new();
    for start in graph.keys() {
        let mut stack: Vec<(String, usize)> = vec![(start.clone(), 0)];
        let mut path = vec![start.clone()];
        while let Some((node, idx)) = stack.last().cloned() {
            let edges = graph.get(&node).cloned().unwrap_or_default();
            if idx >= edges.len() {
                stack.pop();
                path.pop();
                continue;
            }
            stack.last_mut().unwrap().1 += 1;
            let (next, pos, file) = &edges[idx];
            if next == start {
                let mut cyc = path.clone();
                cyc.sort();
                if reported.insert(cyc.join(",")) && start == &cyc[0] {
                    let shown = format!("{} -> {}", path.join(" -> "), start);
                    out.push(Diagnostic::error("E0504", file, pos.line, pos.col, format!("module dependency cycle: {shown}")).symbol(next));
                }
            } else if !path.contains(next) {
                stack.push((next.clone(), 0));
                path.push(next.clone());
            }
        }
    }
}

pub fn lint(p: &Program) -> Vec<Diagnostic> {
    let mut out = vec![];
    import_cycles(p, &mut out);
    let defs: HashMap<String, Vec<String>> = {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        for f in &p.files {
            m.entry(module_of(&f.name)).or_default().extend(defined_names(f));
        }
        m
    };
    for f in p.files.iter().filter(|f| !f.external) {
        let refs = file_refs(f);
        for item in &f.items {
            match item {
                Item::Fn(d) => check_fn(d, &f.name, &mut out),
                Item::Implementation(i) => i.fns.iter().for_each(|d| check_fn(d, &f.name, &mut out)),
                Item::Import(im) => {
                    if defs.get(&im.path).is_some_and(|names| !names.iter().any(|n| refs.contains(n))) {
                        out.push(Diagnostic::warning("W0706", &f.name, im.pos.line, im.pos.col, format!("import `{}` is never used", im.path)).symbol(&im.path).fix("remove the import"));
                    }
                }
                _ => {}
            }
        }
    }
    out
}
