//! Symbol and effect graph, and test selection from it (no cache; see plan phase 5).
use nerva_parser::*;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Serialize, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: String,
}

#[derive(Serialize, Debug)]
pub struct Graph {
    pub nodes: Vec<String>,
    pub edges: Vec<Edge>,
    /// `fn:` nodes declared `private` (RFC-028); omitted when none, so existing graph JSON is unchanged.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub private: Vec<String>,
}

pub(crate) fn calls_block(b: &Block, out: &mut Vec<String>) {
    for s in &b.stmts {
        match s {
            Stmt::Let { value, .. } => calls_expr(value, out),
            Stmt::Expr { expr } | Stmt::Assert { expr, .. } => calls_expr(expr, out),
            Stmt::Bind { args, .. } => args.iter().for_each(|a| calls_expr(a, out)),
            Stmt::For { iter, body, .. } => {
                calls_expr(iter, out);
                calls_block(body, out);
            }
        }
    }
    if let Some(t) = &b.tail {
        calls_expr(t, out);
    }
}

fn calls_expr(e: &Expr, out: &mut Vec<String>) {
    match &e.kind {
        ExprKind::Call { callee, args } | ExprKind::Spawn { callee, args, .. } => {
            out.push(callee.clone());
            args.iter().for_each(|a| calls_expr(a, out));
        }
        ExprKind::Binary { left, right, .. } => {
            calls_expr(left, out);
            calls_expr(right, out);
        }
        ExprKind::If { cond, then, els } => {
            calls_expr(cond, out);
            calls_block(then, out);
            calls_block(els, out);
        }
        ExprKind::Match { scrutinee, arms } => {
            calls_expr(scrutinee, out);
            arms.iter().for_each(|a| calls_expr(&a.body, out));
        }
        ExprKind::Try { operand } | ExprKind::Neg { operand } | ExprKind::Not { operand } | ExprKind::Field { operand, .. } => calls_expr(operand, out),
        ExprKind::Scope { body } => calls_block(body, out),
        ExprKind::With { lock, body, .. } => {
            calls_expr(lock, out);
            calls_block(body, out);
        }
        _ => {}
    }
}

pub fn build(p: &Program) -> Graph {
    let items: Vec<&Item> = p.files.iter().flat_map(|f| &f.items).collect();
    let fns: HashSet<&str> = items.iter().filter_map(|i| if let Item::Fn(f) = i { Some(f.name.as_str()) } else { None }).collect();
    let (mut nodes, mut edges) = (BTreeSet::new(), BTreeSet::new());
    let mut edge = |nodes: &mut BTreeSet<String>, from: &str, to: String, kind: &str| {
        nodes.insert(from.to_string());
        nodes.insert(to.clone());
        edges.insert(Edge { from: from.into(), to, kind: kind.into() });
    };
    for item in items.iter().copied() {
        match item {
            Item::Fn(f) => {
                let me = format!("fn:{}", f.name);
                nodes.insert(me.clone());
                for n in &f.needs {
                    edge(&mut nodes, &me, format!("cap:{}", n.name), "needs");
                }
                let mut cs = vec![];
                calls_block(&f.body, &mut cs);
                for c in cs.iter().filter(|c| fns.contains(c.as_str())) {
                    edge(&mut nodes, &me, format!("fn:{c}"), "calls");
                }
            }
            Item::Test(t) => {
                let me = format!("test:{}", t.id());
                nodes.insert(me.clone());
                for s in &t.body.stmts {
                    if let Stmt::Bind { cap, provider, .. } = s {
                        edge(&mut nodes, &me, format!("cap:{cap}"), "binds");
                        edge(&mut nodes, &me, format!("impl:{provider}"), "uses");
                    }
                }
                let mut cs = vec![];
                calls_block(&t.body, &mut cs);
                for c in cs.iter().filter(|c| fns.contains(c.as_str())) {
                    edge(&mut nodes, &me, format!("fn:{c}"), "calls");
                }
            }
            Item::Contract(c) => {
                nodes.insert(format!("cap:{}", c.name));
            }
            Item::Implementation(i) => {
                let me = format!("impl:{}", i.name);
                for c in &i.contracts {
                    edge(&mut nodes, &me, format!("cap:{}", c.name), "satisfies");
                }
                for f in &i.fns {
                    for n in &f.needs {
                        edge(&mut nodes, &me, format!("cap:{}", n.name), "needs");
                    }
                    let mut cs = vec![];
                    calls_block(&f.body, &mut cs);
                    for c in cs.iter().filter(|c| fns.contains(c.as_str())) {
                        edge(&mut nodes, &me, format!("fn:{c}"), "calls");
                    }
                }
            }
            Item::Application(a) => {
                let me = format!("app:{}", a.name);
                nodes.insert(me.clone());
                for b in &a.binds {
                    edge(&mut nodes, &me, format!("impl:{}", b.implementation), "binds");
                }
                if let Some(s) = &a.start {
                    edge(&mut nodes, &me, format!("fn:{}", s.name), "starts");
                }
            }
            Item::Type(_) | Item::Import(_) | Item::Record(_) | Item::Class(_) | Item::TestFor(_) => {}
        }
    }
    let private = items.iter().filter_map(|i| if let Item::Fn(f) = i { f.private.then(|| format!("fn:{}", f.name)) } else { None }).collect();
    Graph { nodes: nodes.into_iter().collect(), edges: edges.into_iter().collect(), private }
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Scope {
    pub direct: usize,
    pub transitive: usize,
    pub contract: usize,
    pub integration: usize,
}

#[derive(Serialize, Debug)]
pub struct Impact {
    pub scope: Scope,
    pub recommended: usize,
    pub full: usize,
    /// `complete` when every changed symbol is in the graph; `incomplete` widens to all tests.
    /// `conservative` is reserved for plugin points, which do not exist yet.
    pub confidence: &'static str,
    pub tests: Vec<String>,
}

fn module_of_name(p: &Program) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for f in &p.files {
        for i in &f.items {
            let name = match i {
                Item::Fn(d) => &d.name,
                Item::Implementation(d) => &d.name,
                _ => continue,
            };
            m.insert(name.clone(), crate::module_of(&f.name));
        }
    }
    m
}

/// Which tests a change can affect (RFC-008). Scope precedence per test: contract, direct, transitive;
/// `integration` additionally counts selected tests that touch two or more modules.
/// Contract scope approximates "conformance suite": a test that binds an implementation of the changed contract.
pub fn impact(p: &Program, g: &Graph, changed: &[String]) -> Impact {
    let tests: Vec<String> = g.nodes.iter().filter_map(|n| n.strip_prefix("test:").map(String::from)).collect();
    let mut targets: HashSet<String> = HashSet::new();
    let mut complete = true;
    for c in changed {
        let mut hits: Vec<String> = ["fn", "cap", "impl", "test"].iter().map(|k| format!("{k}:{c}")).filter(|id| g.nodes.contains(id)).collect();
        // a class name stands for all of its functions
        let prefix = format!("fn:{c}.");
        hits.extend(g.nodes.iter().filter(|n| n.starts_with(&prefix)).cloned());
        complete &= !hits.is_empty();
        targets.extend(hits);
    }
    let full = tests.len();
    let mut adj: HashMap<&str, Vec<&Edge>> = HashMap::new();
    for e in &g.edges {
        adj.entry(&e.from).or_default().push(e);
    }
    // implementations whose tests count as contract tests: the changed impls, and every impl of a changed contract
    let mut contract_impls: HashSet<String> = targets.iter().filter(|t| t.starts_with("impl:")).cloned().collect();
    for e in &g.edges {
        if e.kind == "satisfies" && targets.contains(&e.to) {
            contract_impls.insert(e.from.clone());
        }
    }
    let modules = module_of_name(p);
    let mut out = Impact { scope: Scope::default(), recommended: 0, full, confidence: if complete { "complete" } else { "incomplete" }, tests: vec![] };
    for t in tests {
        let me = format!("test:{t}");
        let edges = adj.get(me.as_str()).cloned().unwrap_or_default();
        let reaches = {
            let (mut seen, mut stack) = (HashSet::new(), vec![me.clone()]);
            let mut hit = false;
            while let Some(n) = stack.pop() {
                if targets.contains(&n) {
                    hit = true;
                    break;
                }
                if seen.insert(n.clone()) {
                    stack.extend(adj.get(n.as_str()).into_iter().flatten().map(|e| e.to.clone()));
                }
            }
            hit
        };
        if complete && !reaches {
            continue;
        }
        out.recommended += 1;
        out.tests.push(t.clone());
        let uses_contract_impl = edges.iter().any(|e| e.kind == "uses" && contract_impls.contains(&e.to));
        let direct = targets.contains(&me) || edges.iter().any(|e| targets.contains(&e.to));
        if !complete {
            // widened: nothing is known about why; count them as transitive
            out.scope.transitive += 1;
        } else if uses_contract_impl {
            out.scope.contract += 1;
        } else if direct {
            out.scope.direct += 1;
        } else {
            out.scope.transitive += 1;
        }
        let touched: HashSet<&String> = edges
            .iter()
            .filter(|e| e.kind == "calls" || e.kind == "uses")
            .filter_map(|e| e.to.split_once(':').and_then(|(_, n)| modules.get(n)))
            .collect();
        if touched.len() >= 2 {
            out.scope.integration += 1;
        }
    }
    out
}

/// `pure` when nothing the test reaches (through calls and the implementations it binds) declares `needs`;
/// `unpure` otherwise. Pure tests need no doubles and run fast, so they can run first or on their own.
pub fn categories(g: &Graph) -> HashMap<String, &'static str> {
    let mut adj: HashMap<&str, Vec<&Edge>> = HashMap::new();
    for e in &g.edges {
        adj.entry(&e.from).or_default().push(e);
    }
    // `needs X` on a contract is an injected dependency: the test's `bind` supplies it, and the bound
    // implementation's own `needs` are followed through the `uses` edge. Only real capabilities count here.
    let contracts: HashSet<&str> = g.edges.iter().filter(|e| e.kind == "satisfies").map(|e| e.to.as_str()).collect();
    let mut out = HashMap::new();
    for t in g.nodes.iter().filter_map(|n| n.strip_prefix("test:")) {
        let (mut seen, mut stack) = (HashSet::new(), vec![format!("test:{t}")]);
        let mut unpure = false;
        while let Some(n) = stack.pop() {
            if !seen.insert(n.clone()) {
                continue;
            }
            for e in adj.get(n.as_str()).into_iter().flatten() {
                match e.kind.as_str() {
                    "needs" if !contracts.contains(e.to.as_str()) => unpure = true,
                    "calls" | "uses" => stack.push(e.to.clone()),
                    _ => {}
                }
            }
        }
        out.insert(t.to_string(), if unpure { "unpure" } else { "pure" });
    }
    out
}

/// How far a test reaches (ADR 0007): `acceptance` when its `test for` target is an application;
/// `integration` when it calls into a class other than its target; `unit` otherwise. Bound doubles are
/// implementations, not classes, so they never make a test an integration test.
/// Takes the lowered program: `TestDecl.target` carries the `test for` target, rows included.
pub fn scopes(p: &Program, g: &Graph) -> HashMap<String, &'static str> {
    let mut adj: HashMap<&str, Vec<&Edge>> = HashMap::new();
    for e in &g.edges {
        adj.entry(&e.from).or_default().push(e);
    }
    let items = || p.files.iter().flat_map(|f| &f.items);
    let apps: HashSet<&str> = items().filter_map(|i| if let Item::Application(a) = i { Some(a.name.as_str()) } else { None }).collect();
    let mut out = HashMap::new();
    for t in items().filter_map(|i| if let Item::Test(t) = i { Some(t) } else { None }) {
        let id = t.id();
        // a test outside a `test for` block has no target: nothing to compare against, so it is a unit test
        let Some(target) = &t.target else {
            out.insert(id, "unit");
            continue;
        };
        if apps.contains(target.as_str()) {
            out.insert(id, "acceptance");
            continue;
        }
        let prefix = format!("fn:{target}.");
        let (mut seen, mut stack) = (HashSet::new(), vec![format!("test:{id}")]);
        let mut other = false;
        while let Some(n) = stack.pop() {
            if !seen.insert(n.clone()) {
                continue;
            }
            other |= n.starts_with("fn:") && !n.starts_with(&prefix);
            for e in adj.get(n.as_str()).into_iter().flatten().filter(|e| e.kind == "calls" || e.kind == "uses") {
                stack.push(e.to.clone());
            }
        }
        out.insert(id, if other { "integration" } else { "unit" });
    }
    out
}

/// Tests that can reach a changed symbol. A changed name that is not in the graph means the
/// analysis is incomplete, so every test is selected.
pub fn affected(p: &Program, g: &Graph, changed: &[String]) -> Vec<String> {
    impact(p, g, changed).tests
}

/// Files whose diagnostics matter for a change: the files defining a changed symbol and every file
/// that imports them, transitively. None means a changed name is unknown, so every file is affected.
pub fn affected_files(p: &Program, changed: &[String]) -> Option<HashSet<String>> {
    let defs = |f: &SourceFile| -> Vec<String> {
        f.items
            .iter()
            .filter_map(|i| match i {
                Item::Fn(d) => Some(d.name.clone()),
                Item::Type(d) => Some(d.name.clone()),
                Item::Record(d) => Some(d.name.clone()),
                Item::Contract(d) => Some(d.name.clone()),
                Item::Implementation(d) => Some(d.name.clone()),
                Item::Test(d) => Some(d.name.clone()),
                _ => None,
            })
            .collect()
    };
    let mut files: HashSet<String> = HashSet::new();
    for c in changed {
        let owners: Vec<&SourceFile> = p.files.iter().filter(|f| defs(f).iter().any(|n| n == c || n.split_once('.').is_some_and(|(cls, _)| cls == c))).collect();
        if owners.is_empty() {
            return None;
        }
        files.extend(owners.iter().map(|f| f.name.clone()));
    }
    loop {
        let mods: HashSet<String> = p.files.iter().filter(|f| files.contains(&f.name)).map(|f| crate::module_of(&f.name)).collect();
        let more: Vec<String> = p
            .files
            .iter()
            .filter(|f| !files.contains(&f.name) && f.items.iter().any(|i| matches!(i, Item::Import(im) if mods.contains(&im.path))))
            .map(|f| f.name.clone())
            .collect();
        if more.is_empty() {
            return Some(files);
        }
        files.extend(more);
    }
}

fn neighbours(g: &Graph, node: &str, forward: bool) -> Vec<String> {
    let mut out: Vec<String> = g
        .edges
        .iter()
        .filter(|e| e.kind == "calls" && if forward { e.from == node } else { e.to == node })
        .map(|e| if forward { &e.to } else { &e.from })
        .filter(|n| !n.starts_with("test:"))
        .map(|n| n.strip_prefix("fn:").unwrap_or(n).to_string())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Who calls `node` (`fn:Class.f` or `impl:Class`), tests excluded; functions bare, implementations as `impl:Class`.
pub fn callers(g: &Graph, node: &str) -> Vec<String> {
    neighbours(g, node, false)
}

/// What `node` calls, in the same form as `callers`.
pub fn callees(g: &Graph, node: &str) -> Vec<String> {
    neighbours(g, node, true)
}
