//! Symbol and effect graph, and test selection from it (no cache; see plan phase 5).
use nerva_parser::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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
    /// `fn:` nodes declared `protected` (RFC-035); omitted when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub protected: Vec<String>,
    /// `class:Name` to its keyword, for the classes that are not plain `class` (RFC-038); omitted when none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub kinds: BTreeMap<String, String>,
    /// `class:Name` to the normalised description of a usecase; omitted when none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub descriptions: BTreeMap<String, String>,
}

struct Calls<'a>(&'a mut Vec<String>);

impl Visit for Calls<'_> {
    fn expr(&mut self, e: &Expr) {
        if let ExprKind::Call { callee, .. } | ExprKind::Spawn { callee, .. } = &e.kind {
            self.0.push(callee.clone());
        }
        if let ExprKind::MethodCall { name, .. } = &e.kind {
            self.0.push(format!("_.{name}")); // the receiver's class is unknown here: `resolve` fans out to every instance function `name`
        }
        if let ExprKind::Call { callee, args, .. } = &e.kind {
            if let (true, Some(Expr { kind: ExprKind::Var { name }, .. })) = (FN_ARG_BUILTINS.contains(&callee.as_str()), fn_arg_index(callee).and_then(|i| args.get(i))) {
                self.0.push(name.clone());
            }
            if let Some(Expr { kind: ExprKind::Var { name }, .. }) = handler_arg_index(callee, args.len()).and_then(|i| args.get(i)) {
                self.0.push(name.clone());
            }
        }
    }
}

pub(crate) fn calls_block(b: &Block, out: &mut Vec<String>) {
    walk_block(&mut Calls(out), b);
}

/// `obj.f(x)` has no static receiver type here, so it is an edge to every instance function named `f` (an
/// over-approximation, which only widens what `impact` selects).
fn resolve(cs: Vec<String>, fns: &HashSet<&str>, methods: &HashMap<&str, Vec<&str>>, parents: &HashMap<&str, &str>) -> Vec<String> {
    cs.into_iter()
        .flat_map(|c| match c.rsplit_once('.') {
            Some((class, f)) if !fns.contains(c.as_str()) => {
                // `Child.f` defined by an ancestor: the call is that definition
                let mut cur = parents.get(class).copied();
                for _ in 0..parents.len() + 1 {
                    let Some(p) = cur else { break };
                    let full = format!("{p}.{f}");
                    if fns.contains(full.as_str()) {
                        return vec![full];
                    }
                    cur = parents.get(p).copied();
                }
                methods.get(f).into_iter().flatten().map(|m| m.to_string()).collect()
            }
            _ => vec![c],
        })
        .collect()
}

pub fn build(p: &Program) -> Graph {
    let items: Vec<&Item> = p.files.iter().flat_map(|f| &f.items).collect();
    let fns: HashSet<&str> = items.iter().filter_map(|i| if let Item::Fn(f) = i { Some(f.name.as_str()) } else { None }).collect();
    let parents: HashMap<&str, &str> = items.iter().filter_map(|i| if let Item::Record(r) = i { r.extends.as_deref().map(|p| (r.name.as_str(), p)) } else { None }).collect();
    let mut methods: HashMap<&str, Vec<&str>> = HashMap::new();
    for i in &items {
        if let Item::Fn(f) = i {
            if f.params.first().is_some_and(|p| p.name == "self") {
                methods.entry(f.name.rsplit('.').next().unwrap_or(&f.name)).or_default().push(f.name.as_str());
            }
        }
    }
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
                let cs = resolve(cs, &fns, &methods, &parents);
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
                let cs = resolve(cs, &fns, &methods, &parents);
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
                    let cs = resolve(cs, &fns, &methods, &parents);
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
                if let Some(f) = a.start_fn() {
                    edge(&mut nodes, &me, format!("fn:{f}"), "starts");
                }
            }
            Item::Type(_) | Item::Import(_) | Item::Record(_) | Item::Class(_) | Item::TestFor(_) => {}
        }
    }
    // inheritance (RFC-035): `class:Child` extends `class:Parent`; a call to an overridden function may run the override
    for (child, parent) in &parents {
        edge(&mut nodes, &format!("class:{child}"), format!("class:{parent}"), "extends");
    }
    for i in &items {
        let Item::Fn(f) = i else { continue };
        let (Some((class, name)), true) = (f.name.split_once('.'), f.is_override) else { continue };
        let mut cur = parents.get(class).copied();
        for _ in 0..parents.len() + 1 {
            let Some(p) = cur else { break };
            if fns.contains(format!("{p}.{name}").as_str()) {
                edge(&mut nodes, &format!("fn:{p}.{name}"), format!("fn:{}", f.name), "overrides");
                break;
            }
            cur = parents.get(p).copied();
        }
    }
    let with = |v: Visibility| items.iter().filter_map(|i| if let Item::Fn(f) = i { (f.visibility == v).then(|| format!("fn:{}", f.name)) } else { None }).collect();
    let (mut kinds, mut descriptions) = (BTreeMap::new(), BTreeMap::new());
    for i in &items {
        let Item::Class(c) = i else { continue };
        // an infra's node is its implementation (`impl:`); a usecase's is its class
        let node = if c.kind == DeclKind::Infra { format!("impl:{}", c.name) } else { format!("class:{}", c.name) };
        kinds.insert(node.clone(), c.kind.keyword().to_string());
        if let Some(d) = &c.description {
            descriptions.insert(node, description_text(d));
        }
    }
    Graph { nodes: nodes.into_iter().collect(), edges: edges.into_iter().collect(), private: with(Visibility::Private), protected: with(Visibility::Protected), kinds, descriptions }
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

/// The `cap:` nodes of the std contracts whose default implementation declares a capability.
fn std_effectful_contracts(p: &Program) -> HashSet<String> {
    p.files
        .iter()
        .filter(|f| f.name.starts_with("std/"))
        .flat_map(|f| &f.items)
        .filter_map(|i| if let Item::Implementation(m) = i { Some(m) } else { None })
        .filter(|m| m.fns.iter().any(|f| f.needs.iter().any(|n| crate::ty::CAPS.contains(&n.name.as_str()))))
        .flat_map(|m| m.contracts.iter().map(|c| format!("cap:{}", c.name)))
        .collect()
}

/// `pure` when nothing the test reaches (through calls and the implementations it binds) declares `needs`;
/// `unpure` otherwise. Pure tests need no doubles and run fast, so they can run first or on their own.
pub fn categories(p: &Program, g: &Graph) -> HashMap<String, &'static str> {
    let effectful = std_effectful_contracts(p);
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
        let bound: HashSet<&str> = adj.get(format!("test:{t}").as_str()).into_iter().flatten().filter(|e| e.kind == "binds").map(|e| e.to.as_str()).collect();
        while let Some(n) = stack.pop() {
            if !seen.insert(n.clone()) {
                continue;
            }
            for e in adj.get(n.as_str()).into_iter().flatten() {
                match e.kind.as_str() {
                    "needs" if !contracts.contains(e.to.as_str()) => unpure = true,
                    // a std contract the test does not bind runs its default implementation, which may need a capability
                    "needs" if !bound.contains(e.to.as_str()) && effectful.contains(e.to.as_str()) => unpure = true,
                    "calls" | "uses" => stack.push(e.to.clone()),
                    _ => {}
                }
            }
        }
        out.insert(t.to_string(), if unpure { "unpure" } else { "pure" });
    }
    out
}

/// How far a test reaches (ADR 0007): `acceptance` when its `test for` target is an application; `integration` when
/// it binds a real provider (`RealNative`, `RealDatabase`), so it crosses a real boundary; `unit` otherwise. Doubles
/// (`Mem*`, `Fixed*`) and bound implementations never make a test an integration test: a flow that uses stubs is a unit test.
/// Takes the lowered program: `TestDecl.target` carries the `test for` target, rows included.
pub fn scopes(p: &Program, g: &Graph) -> HashMap<String, &'static str> {
    let items = || p.files.iter().flat_map(|f| &f.items);
    let apps: HashSet<&str> = items().filter_map(|i| if let Item::Application(a) = i { Some(a.name.as_str()) } else { None }).collect();
    let mut out = HashMap::new();
    for t in items().filter_map(|i| if let Item::Test(t) = i { Some(t) } else { None }) {
        let id = t.id();
        // a test outside a `test for` block has no target: nothing to compare against, so it is a unit test
        if t.target.as_ref().is_some_and(|target| apps.contains(target.as_str())) {
            out.insert(id, "acceptance");
            continue;
        }
        let me = format!("test:{id}");
        let real = g.edges.iter().any(|e| e.from == me && e.kind == "uses" && REAL_PROVIDERS.iter().any(|r| e.to == format!("impl:{r}")));
        out.insert(id, if real { "integration" } else { "unit" });
    }
    out
}

/// The providers that reach outside the program (the doubles `Mem*` and `Fixed*` do not).
const REAL_PROVIDERS: &[&str] = &["RealNative", "RealDatabase"];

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
            .flat_map(|i| match i {
                Item::Fn(d) => vec![d.name.clone()],
                Item::Type(d) => std::iter::once(d.name.clone()).chain(d.variants().iter().map(|v| v.name.clone())).collect(),
                Item::Record(d) => vec![d.name.clone()],
                Item::Contract(d) => vec![d.name.clone()],
                Item::Implementation(d) => vec![d.name.clone()],
                Item::Test(d) => vec![d.name.clone()],
                _ => vec![],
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
