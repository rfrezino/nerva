//! Structural limits (RFC-023). Metrics are warnings with fixed thresholds; module import cycles
//! are errors. shortcut: thresholds are constants, not configurable; shadowing is checked only in a function's own block.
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

struct Hooks<'a, 'b> {
    fe: Fe<'a>,
    fs: Fs<'b>,
}

impl Visit for Hooks<'_, '_> {
    fn expr(&mut self, e: &Expr) {
        (self.fe)(e);
    }
    fn stmt(&mut self, s: &Stmt) {
        (self.fs)(s);
    }
}

fn visit_block(b: &Block, fe: Fe, fs: Fs) {
    walk_block(&mut Hooks { fe, fs }, b);
}

fn depth_block(b: &Block) -> usize {
    let mut m = b.tail.as_ref().map_or(0, |t| depth_expr(t));
    for s in &b.stmts {
        m = m.max(match s {
            Stmt::Let { value, .. } => depth_expr(value),
            Stmt::Expr { expr } | Stmt::Assert { expr, .. } => depth_expr(expr),
            Stmt::For { iter, body, .. } => depth_expr(iter).max(1 + depth_block(body)),
            Stmt::Assign { value, .. } => depth_expr(value),
            Stmt::Defer { body, .. } => depth_block(body),
            Stmt::Bind { .. } | Stmt::Continue { .. } | Stmt::Break { .. } => 0,
            Stmt::Return { value, .. } => value.as_ref().map_or(0, depth_expr),
            Stmt::When { cond, then, .. } => depth_expr(cond).max(1 + depth_block(then)),
        });
    }
    m
}

fn depth_expr(e: &Expr) -> usize {
    match &e.kind {
        // the rest of a block after a guard is the `else` that `lower` made; it starts where the guard does and adds no level
        ExprKind::If { cond, then, els } => depth_expr(cond).max(1 + depth_block(then)).max(if els.pos == e.pos { 0 } else { 1 } + depth_block(els)),
        ExprKind::Match { scrutinee, arms } => depth_expr(scrutinee).max(1 + arms.iter().map(|a| depth_expr(&a.body)).max().unwrap_or(0)),
        ExprKind::Call { args, .. } | ExprKind::Spawn { args, .. } | ExprKind::List { items: args } | ExprKind::Dict { items: args } => args.iter().map(depth_expr).max().unwrap_or(0),
        ExprKind::Update { base, fields, .. } => fields.iter().map(|f| depth_expr(&f.value)).max().unwrap_or(0).max(depth_expr(base)),
        ExprKind::Scope { body } | ExprKind::With { body, .. } | ExprKind::Block { body } => 1 + depth_block(body),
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
    /// match arms that an earlier arm already covers
    unreachable: Vec<Pos>,
}

fn metrics(b: &Block) -> Metrics {
    let (mut stmts, mut cyclomatic) = (0usize, 1usize);
    let (mut lets, mut used, mut unreachable) = (vec![], HashSet::new(), vec![]);
    let mut fs_closure = |s: &Stmt| {
        stmts += 1;
        match s {
            Stmt::Let { name, pos, .. } => lets.push((name.clone(), *pos)),
            Stmt::For { .. } | Stmt::Continue { .. } | Stmt::Break { .. } => cyclomatic += 1,
            _ => {}
        }
    };
    let mut branches = 0usize;
    let mut fe_closure = |e: &Expr| match &e.kind {
        ExprKind::Var { name } | ExprKind::Call { callee: name, .. } => {
            used.insert(name.split('.').next().unwrap_or("").to_string());
        }
        ExprKind::If { .. } | ExprKind::Try { .. } | ExprKind::Binary { op: BinOp::And | BinOp::Or | BinOp::Coalesce, .. } => branches += 1,
        ExprKind::Match { arms, .. } => {
            branches += arms.len().saturating_sub(1);
            unreachable.extend(unreachable_arms(arms));
        }
        _ => {}
    };
    visit_block(b, &mut fe_closure, &mut fs_closure);
    // nested blocks' tail expressions are not counted separately; statements plus one tail is the approximation
    Metrics { statements: stmts + 1, cyclomatic: cyclomatic + branches, lets, used, unreachable }
}

/// Arms that can never run: any arm after a catch-all (`_` or a bare name), or a constructor arm after the same
/// constructor with a catch-all payload (`Some(_)` then `Some(1)`). shortcut: literals and nested patterns are not compared.
fn unreachable_arms(arms: &[Arm]) -> Vec<Pos> {
    let catch = |p: &Pat| matches!(p, Pat::Wild | Pat::Var { .. });
    let mut out = vec![];
    for (i, arm) in arms.iter().enumerate() {
        let covered = arms[..i].iter().any(|e| match (&e.pat, &arm.pat) {
            (p, _) if catch(p) => true,
            (Pat::Ctor { name: a, binding: b, .. }, Pat::Ctor { name: c, .. }) => a == c && b.as_deref().is_none_or(catch),
            (Pat::Bool { value: a }, Pat::Bool { value: b }) => a == b,
            _ => false,
        });
        if covered {
            out.push(arm.pos);
        }
    }
    out
}

/// A parameter or `let` that an earlier name in the function's own block already uses: the first value is hidden.
fn shadowed(f: &FnDecl) -> Vec<(String, Pos)> {
    let mut seen: HashSet<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
    let mut out = vec![];
    for s in &f.body.stmts {
        if let Stmt::Let { name, pos, .. } = s {
            if !name.starts_with('_') && !seen.insert(name.as_str()) {
                out.push((name.clone(), *pos));
            }
        }
    }
    out
}

/// `AddTodo`, `doubleIt` and `parseHTTPResponse` as `add_todo`, `double_it` and `parse_http_response`.
pub fn snake_case(name: &str) -> String {
    let cs: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in cs.iter().enumerate() {
        if c.is_uppercase() {
            let prev_lower = i > 0 && (cs[i - 1].is_lowercase() || cs[i - 1].is_ascii_digit());
            let acronym_end = i > 0 && cs[i - 1].is_uppercase() && cs.get(i + 1).is_some_and(|n| n.is_lowercase());
            if prev_lower || acronym_end {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn check_fn(f: &FnDecl, file: &str, signature_fixed: bool, out: &mut Vec<Diagnostic>) {
    let w = |code: &str, msg: String, fix: &str| Diagnostic::warning(code, file, f.pos.line, f.pos.col, msg).symbol(&f.name).fix(fix);
    let depth = depth_block(&f.body);
    if depth > MAX_NESTING {
        out.push(w("W0701", format!("nesting depth {depth} exceeds {MAX_NESTING}"),
            "move the innermost `if`, `for` or `match` into its own function and call it"));
    }
    if f.params.len() > MAX_PARAMS {
        out.push(w("W0703", format!("{} parameters exceed {MAX_PARAMS}", f.params.len()),
            "bundle the parameters that travel together into a record type and pass one value of it"));
    }
    let m = metrics(&f.body);
    if m.statements > MAX_STATEMENTS {
        out.push(w("W0702", format!("{} statements exceed {MAX_STATEMENTS}", m.statements),
            "split the body into helper functions, one per step"));
    }
    if m.cyclomatic > MAX_CYCLOMATIC {
        out.push(w("W0704", format!("cyclomatic complexity {} exceeds {MAX_CYCLOMATIC}", m.cyclomatic),
            "keep this function a flat `match` or `if` chain whose branches call one helper each"));
    }
    let bare = f.name.rsplit('.').next().unwrap_or(&f.name);
    if !signature_fixed && !f.is_override && f.foreign.is_none() && bare.chars().any(char::is_uppercase) {
        out.push(w("W0720", format!("function name `{bare}` is not snake_case"), &format!("rename it to `{}` (`nerva check` does this for you)", snake_case(bare))));
    }
    for pos in &m.unreachable {
        out.push(Diagnostic::warning("W0717", file, pos.line, pos.col, "this match arm can never run: an earlier arm already covers it").symbol(&f.name).fix("remove the arm, or move it before the arm that covers it"));
    }
    // shortcut: only private functions; a public one may be a handler, a callback or an override whose signature is fixed from outside
    if !signature_fixed && matches!(f.visibility, Visibility::Private) && f.foreign.is_none() && !f.is_override {
        for p in &f.params {
            if !p.name.starts_with('_') && !m.used.contains(&p.name) {
                out.push(Diagnostic::warning("W0718", file, p.pos.line, p.pos.col, format!("parameter `{}` is never used", p.name)).symbol(&p.name).fix("remove the parameter and its argument at every call, or prefix it with `_`"));
            }
        }
    }
    for (name, pos) in shadowed(f) {
        out.push(Diagnostic::warning("W0719", file, pos.line, pos.col, format!("`{name}` hides an earlier parameter or `let` of the same name")).symbol(&name).fix("give the new value its own name"));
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
                if let Stmt::Let { ty: Some(t), .. } = s {
                    let mut names = HashSet::new();
                    type_refs(t, &mut names);
                    stmt_found.extend(names);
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
            Item::Type(t) => t.alias().iter().for_each(|a| type_refs(a, &mut refs)),
            Item::Record(r) => {
                r.fields.iter().for_each(|p| type_refs(&p.ty, &mut refs));
                r.class.iter().flatten().for_each(|f| type_refs(&f.ty, &mut refs));
                refs.extend(r.extends.clone());
            }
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
                refs.extend(a.extra_starts.iter().map(|s| s.name.clone()));
                if let Some(s) = &a.start {
                    refs.insert(s.name.clone());
                    refs.extend(a.start_fn());
                    refs.extend(s.name.split('.').next().map(String::from));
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
        .flat_map(|i| match i {
            // a qualified function `Class.fn` stands for its class
            Item::Fn(d) => vec![d.name.split('.').next().unwrap_or(&d.name).to_string()],
            // an enum and its variants
            Item::Type(t) => std::iter::once(t.name.clone()).chain(t.variants().iter().map(|v| v.name.clone())).collect(),
            Item::Record(r) => vec![r.name.clone()],
            Item::Contract(c) => vec![c.name.clone()],
            Item::Implementation(m) => vec![m.name.clone()],
            _ => vec![],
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

/// Usecases that call each other, directly or through others, are an error (RFC-038 D9, E0518); one report per
/// cycle, at its alphabetically first usecase. Recursion inside one usecase stays legal.
fn usecase_cycles(p: &Program, out: &mut Vec<Diagnostic>) {
    let mut at: BTreeMap<&str, (&str, Pos)> = BTreeMap::new();
    for f in &p.files {
        for i in &f.items {
            if let Item::Class(c) = i {
                if c.kind == DeclKind::Usecase {
                    at.insert(&c.name, (&f.name, c.pos));
                }
            }
        }
    }
    let mut edges: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for f in &p.files {
        for i in &f.items {
            let Item::Fn(d) = i else { continue };
            let Some((from, _)) = d.name.split_once('.').filter(|(c, _)| at.contains_key(c)) else { continue };
            let mut calls = vec![];
            crate::graph::calls_block(&d.body, &mut calls);
            for c in &calls {
                if let Some((&to, _)) = c.split_once('.').and_then(|(t, _)| at.get_key_value(t)).filter(|(t, _)| **t != from) {
                    edges.entry(from).or_default().insert(to);
                }
            }
        }
    }
    let reach = |s: &str| {
        let (mut seen, mut stack) = (BTreeSet::new(), vec![s]);
        while let Some(n) = stack.pop() {
            for &m in edges.get(n).into_iter().flatten() {
                if seen.insert(m) {
                    stack.push(m);
                }
            }
        }
        seen
    };
    let mut done: BTreeSet<&str> = BTreeSet::new();
    for &a in at.keys() {
        let r = reach(a);
        if !r.contains(a) || done.contains(a) {
            continue;
        }
        let cycle: Vec<&str> = r.iter().copied().filter(|b| reach(b).contains(a)).chain([a]).collect::<BTreeSet<_>>().into_iter().collect();
        done.extend(cycle.iter().copied());
        let (file, pos) = at[a];
        out.push(Diagnostic::error("E0518", file, pos.line, pos.col, format!("usecases call each other: {}", cycle.join(" -> "))).symbol(a).fix("move the shared logic into a third usecase function that neither calls back, or merge the usecases"));
    }
}

/// Without a `start`, `nerva run` needs exactly one `main`; with several it would pick one silently (E0612).
fn ambiguous_entry(p: &Program, out: &mut Vec<Diagnostic>) {
    let app = p.files.iter().flat_map(|f| &f.items).find_map(|i| if let Item::Application(a) = i { Some(a) } else { None });
    if app.is_some_and(|a| a.start.is_some()) {
        return;
    }
    let cands = entry_candidates(p);
    if let [(f, d), _, ..] = cands.as_slice() {
        let names: Vec<&str> = cands.iter().map(|(_, d)| d.name.as_str()).collect();
        let msg = format!("{} functions can start the program and no `start` picks one: {}", names.len(), names.join(", "));
        out.push(Diagnostic::error("E0612", &f.name, d.pos.line, d.pos.col, msg).symbol(&d.name).fix("add `start Class.main` to a `composition`, or rename all but one `main`"));
    }
}

pub fn lint(p: &Program) -> Vec<Diagnostic> {
    let mut out = vec![];
    ambiguous_entry(p, &mut out);
    import_cycles(p, &mut out);
    usecase_cycles(p, &mut out);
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
                Item::Fn(d) => check_fn(d, &f.name, false, &mut out),
                Item::Implementation(i) => i.fns.iter().for_each(|d| check_fn(d, &f.name, true, &mut out)),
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
