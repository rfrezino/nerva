use crate::config::ConfigStore;
use crate::ffi::call_foreign;
use crate::ops::{binary, dec_norm};
use crate::pattern::pat_match;
use crate::run::join_task_if_running;
use crate::s3;
use crate::value::*;
use nerva_parser::*;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

mod call;
mod process;
mod webclient;
mod encoding;
mod eval;
mod fs;
mod hof;
mod json;
pub(crate) mod io;
mod router;
mod serve;

#[derive(Default, Clone)]
struct Caps {
    clock: Option<i64>,
    fs: Option<Arc<Mutex<HashMap<String, Vec<u8>>>>>, // in-memory filesystem when a test binds MemFs; shared by tasks
    args: Option<Vec<String>>, // FixedArgs
    stdin: Option<String>,     // FixedStdin
    tokens: Option<Arc<Mutex<(Vec<String>, usize)>>>, // FixedToken: the tokens and how many were used
    random: Option<Arc<Mutex<(Vec<i64>, usize)>>>, // FixedRandom: the values and how many were used; shared by tasks
    env: Option<HashMap<String, String>>, // FixedEnv
    config: Arc<Mutex<Option<ConfigStore>>>, // the application config, loaded once; shared by tasks and served requests
    state: Arc<Mutex<HashMap<String, String>>>, // State: in-process text values, shared by tasks and served requests; empty at start
    cov: Option<Arc<Mutex<HashSet<usize>>>>, // addresses of the nodes tests reached; set only by `nerva test --coverage`, shared by tasks
    webclient: Option<HashMap<String, String>>, // FixedHttpClient: url -> response body
    process: Option<HashMap<String, String>>, // FixedProcess: program -> standard output
    logs: Option<Arc<Mutex<Vec<String>>>>, // MemLog: the lines logged so far; shared by tasks
    net: bool,  // MemNet: `tcp_serve` validates the handler and returns, no port
    http: bool, // MemHttp: `http_serve` validates the handler and returns, no port
    host: bool, // `run` uses the real machine; tests only see what they bind
}

/// One block's locals. A frame holds a handful of names, so a linear scan beats hashing every lookup.
#[derive(Default)]
pub(crate) struct Scope(Vec<(String, Value)>);

impl Scope {
    pub(crate) fn get(&self, k: &str) -> Option<&Value> {
        self.0.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    pub(crate) fn get_mut(&mut self, k: &str) -> Option<&mut Value> {
        self.0.iter_mut().rev().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    pub(crate) fn contains_key(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    pub(crate) fn insert(&mut self, k: String, v: Value) {
        match self.get_mut(&k) {
            Some(slot) => *slot = v,
            None => self.0.push((k, v)),
        }
    }
}

impl FromIterator<(String, Value)> for Scope {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(it: I) -> Self {
        let mut s = Scope::default();
        for (k, v) in it {
            s.insert(k, v);
        }
        s
    }
}

pub(crate) struct Interp<'a> {
    pub(crate) fns: HashMap<&'a str, &'a FnDecl>,
    newtypes: HashSet<&'a str>,
    variants: HashSet<&'a str>, // fieldless enum variants (RFC-036)
    types: Arc<nerva_runtime::jsontypes::Types>,   // the same, owned, for the runtime's typed JSON decoder
    impls: HashMap<&'a str, &'a ImplDecl>,
    records: HashMap<&'a str, &'a RecordDecl>,
    pub(crate) bindings: HashMap<String, String>, // contract -> implementation, from `bind` in a test or application
    env: Vec<Scope>,
    caps: Caps,
    depth: usize,
    pub(crate) max_depth: usize, // call-depth cap; the real stack behind it is sized by `run::on_big_stack`
    pub(crate) prog: Option<Arc<Program>>, // set so `spawn` can hand the program to a new thread
    scopes: Vec<Vec<TaskRef>>,  // tasks started in each open `scope`
    pub(crate) row_names: Vec<String>, // names an `each` row bound, shown when an assertion fails
    pub(crate) failure: Option<Failure>, // what the last failed assertion saw
    pub(crate) stmt_pos: Option<Pos>,    // the test-body statement being run, for errors raised deeper down
    pub(crate) trace: Vec<String>,       // functions an error unwound through, innermost first
    trail: Option<Trail>,                // where the most recently created `Err` came from and the `?` it passed through
    frames: Vec<&'a FnDecl>,             // user functions being run, innermost last
    files: &'a [SourceFile],
}

/// Where an `Err` was created or passed through with `?`.
#[derive(serde::Serialize, Debug, Clone)]
pub struct Site {
    pub function: String,
    pub file: String,
    pub line: u32,
    pub col: u32,
}

/// Out of band, so `==`, `show` and `match` on `Err` do not change. Attached to a report only while its payload equals the reported Err's.
struct Trail {
    payload: Value,
    origin: Site,
    propagated: Vec<Site>,
}

/// Most `?` hops kept per trail. Shortcut: deeper hops are dropped; raise it if a real chain needs more.
const MAX_HOPS: usize = 64;

/// Everything an assertion saw when it failed; `run_tests` adds the test's own details.
#[derive(serde::Serialize, Debug, Default, Clone)]
pub struct Failure {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub assertion: String,
    /// `assertion`, or the kind of the runtime error that stopped the test (see `Kind`).
    pub kind: String,
    /// The reason given as `assert <expr> "<why>"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<Side>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Side>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub row: Vec<Binding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    /// On a runtime error: the functions it unwound through, innermost first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trace: Vec<String>,
    /// The text of the failing line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Set when the test stopped on a runtime error instead of a failed assertion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// When a compared side is an `Err`: where it was created, and the `?` it passed through.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Site>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub propagated: Vec<Site>,
}

/// A name an `each` row bound, and its value.
#[derive(serde::Serialize, Debug, Clone)]
pub struct Binding {
    pub name: String,
    pub value: String,
}

/// One side of a failed comparison: its source and the value it had.
#[derive(serde::Serialize, Debug, Clone)]
pub struct Side {
    pub source: String,
    pub value: String,
}

pub(crate) fn items(p: &Program) -> impl Iterator<Item = &Item> {
    p.files.iter().flat_map(|f| &f.items)
}

impl<'a> Interp<'a> {
    pub(crate) fn new(p: &'a Program, host: bool) -> Self {
        let mut fns = HashMap::new();
        let mut newtypes = HashSet::new();
        let mut variants = HashSet::new();
        let mut impls = HashMap::new();
        let mut records = HashMap::new();
        let mut types = nerva_runtime::jsontypes::Types::default();
        for i in items(p) {
            match i {
                Item::Implementation(m) => {
                    impls.insert(m.name.as_str(), m);
                }
                Item::Fn(f) => {
                    fns.insert(f.name.as_str(), f);
                }
                Item::Type(t) => {
                    if let Some(inner) = t.alias() {
                        newtypes.insert(t.name.as_str());
                        types.aliases.insert(t.name.clone(), crate::interp::json::ty_of(inner));
                    } else {
                        types.enums.insert(t.name.clone(), t.variants().iter().map(|v| v.name.clone()).collect());
                    }
                    variants.extend(t.variants().iter().map(|v| v.name.as_str()));
                }
                Item::Record(r) => {
                    records.insert(r.name.as_str(), r);
                    if r.class.is_none() {
                        types.records.insert(r.name.clone(), r.fields.iter().map(|f| (f.name.clone(), crate::interp::json::ty_of(&f.ty))).collect());
                    }
                }
                Item::Test(_) | Item::Import(_) | Item::Contract(_) | Item::Application(_) | Item::Class(_) | Item::TestFor(_) => {}
            }
        }
        // the prelude's default implementations; a `bind` in the composition or a test replaces them
        let bindings = p.files.iter().filter(|f| f.name.starts_with("std/")).flat_map(|f| &f.items).filter_map(|i| if let Item::Implementation(m) = i { Some(m) } else { None }).flat_map(|m| m.contracts.iter().map(|c| (c.name.clone(), m.name.clone()))).collect();
        Interp { fns, newtypes, variants, types: Arc::new(types), impls, records, bindings, env: vec![Scope::default()], caps: Caps { host, ..Caps::default() }, depth: 0, max_depth: 1000, prog: None, scopes: vec![], row_names: vec![], failure: None, stmt_pos: None, trace: vec![], trail: None, frames: vec![], files: &p.files }
    }

    pub(crate) fn set_cov(&mut self, c: Option<Arc<Mutex<HashSet<usize>>>>) {
        self.caps.cov = c;
    }

    /// Records that the program node `node` ran; a no-op unless coverage is on.
    fn hit<T>(&self, node: &T) {
        if let Some(c) = &self.caps.cov {
            c.lock().unwrap_or_else(|e| e.into_inner()).insert(node as *const T as usize);
        }
    }

    pub(super) fn block(&mut self, b: &Block) -> R {
        self.env.push(Scope::default());
        let r = self.block_inner(b);
        self.env.pop();
        r
    }

    pub(super) fn block_inner(&mut self, b: &Block) -> R {
        for s in &b.stmts {
            self.stmt(s)?;
        }
        match &b.tail {
            Some(e) => self.eval(e),
            None => Ok(Value::Unit),
        }
    }

    /// A test body: its statements run in order and a `teardown` (a `Stmt::Defer` that `lower` put first) runs when the
    /// body ends, in the same scope, also after a failure. The body's outcome wins; a failing teardown shows only when the body passed.
    pub(super) fn test_body(&mut self, b: &Block) -> R {
        self.env.push(Scope::default());
        let mut deferred = vec![];
        let mut r = Ok(Value::Unit);
        for s in &b.stmts {
            if let Stmt::Defer { body, .. } = s {
                deferred.push(body);
            } else if let Err(e) = self.stmt(s) {
                r = Err(e);
                break;
            }
        }
        if let (Ok(_), Some(e)) = (&r, &b.tail) {
            r = self.eval(e);
        }
        for body in deferred.into_iter().rev() {
            let t = self.block(body);
            if r.is_ok() {
                r = t;
            }
        }
        self.env.pop();
        r
    }

    /// `block`, but the tail expression may come back as `Ctl::Tail` (see `eval_tail`).
    pub(super) fn block_tail(&mut self, b: &Block) -> R {
        self.env.push(Scope::default());
        let r = (|| {
            for s in &b.stmts {
                self.stmt(s)?;
            }
            match &b.tail {
                Some(e) => self.eval_tail(e),
                None => Ok(Value::Unit),
            }
        })();
        self.env.pop();
        r
    }

    pub(super) fn stmt(&mut self, s: &Stmt) -> Result<(), Ctl> {
        self.hit(s);
        if self.depth == 0 {
            self.stmt_pos = Some(match s {
                Stmt::Let { pos, .. } | Stmt::Assert { pos, .. } | Stmt::For { pos, .. } | Stmt::Bind { pos, .. } | Stmt::Assign { pos, .. } | Stmt::Defer { pos, .. } | Stmt::Continue { pos } | Stmt::Break { pos } | Stmt::Return { pos, .. } | Stmt::When { pos, .. } => *pos,
                Stmt::Expr { expr } => expr.pos,
            });
        }
        match s {
            Stmt::Let { name, value, .. } => {
                let v = self.eval(value)?;
                self.env.last_mut().unwrap().insert(name.clone(), v);
            }
            Stmt::Expr { expr } => {
                self.eval(expr)?;
            }
            // run at the end of the test body by `run_test_body`
            Stmt::Defer { .. } => {}
            Stmt::Continue { .. } => return Err(Ctl::Continue),
            Stmt::Break { .. } => return Err(Ctl::Break),
            Stmt::Return { value, .. } => {
                let v = match value {
                    Some(e) => self.eval(e)?,
                    None => Value::Unit,
                };
                return Err(Ctl::Ret(v));
            }
            // `lower` rewrites it before a program runs
            Stmt::When { .. } => {}
            Stmt::Assert { pos, expr, msg } => {
                // a comparison is evaluated side by side, once, so a failure can show both values
                let mut trail = None;
                let (result, sides) = match &expr.kind {
                    ExprKind::Binary { op: op @ (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge), left, right } => {
                        let (l, r) = (self.eval(left)?, self.eval(right)?);
                        let side = |e: &Expr, v: &Value| Side { source: render_expr(e), value: show(v) };
                        let sides = (side(left, &l), side(right, &r));
                        trail = self.trail_for(&l).or_else(|| self.trail_for(&r));
                        (binary(*op, l, r)?, Some(sides))
                    }
                    _ => (self.eval(expr)?, None),
                };
                if result != Value::Bool(true) {
                    let row = self.row_names.iter().filter_map(|n| self.env.iter().rev().find_map(|f| f.get(n)).map(|v| Binding { name: n.clone(), value: show(v) })).collect();
                    let (left, right) = sides.map_or((None, None), |(l, r)| (Some(l), Some(r)));
                    self.failure = Some(Failure { line: pos.line, col: pos.col, assertion: render_expr(expr), kind: "assertion".into(), message: msg.clone(), left, right, row, origin: trail.as_ref().map(|t| t.0.clone()), propagated: trail.map(|t| t.1).unwrap_or_default(), ..Failure::default() });
                    return Err(Ctl::Fail(ErrorKind::Internal, "assertion failed".into()));
                }
            }
            Stmt::For { var, iter, body, .. } => {
                let Value::List(items) = self.eval(iter)? else { return Err(Ctl::Fail(ErrorKind::Internal, "`for` needs a list".into())) };
                for item in items.iter().cloned() {
                    self.env.push(Scope(vec![(var.clone(), item)]));
                    let r = self.block(body);
                    self.env.pop();
                    match r {
                        Err(Ctl::Continue) => {}
                        Err(Ctl::Break) => break,
                        r => {
                            r?;
                        }
                    }
                }
            }
            Stmt::Assign { target, value, .. } => {
                let v = self.eval(value)?;
                self.assign(target, v)?;
            }
            Stmt::Bind { cap, provider, .. } if self.impls.contains_key(provider.as_str()) => {
                self.bindings.insert(cap.clone(), provider.clone());
            }
            Stmt::Bind { provider, args, .. } => {
                let vs = args.iter().map(|a| self.eval(a)).collect::<Result<Vec<_>, _>>()?;
                match (provider.as_str(), vs.first()) {
                    ("FixedClock", Some(Value::Int(n))) => self.caps.clock = Some(*n),
                    ("FixedArgs", Some(Value::Str(a))) => self.caps.args = Some(a.split_whitespace().map(String::from).collect()),
                    ("FixedRandom", Some(Value::Str(t))) => {
                        self.caps.random = Some(Arc::new(Mutex::new((t.split_whitespace().filter_map(|w| w.parse().ok()).collect(), 0))))
                    }
                    ("FixedToken", Some(Value::Str(t))) => self.caps.tokens = Some(Arc::new(Mutex::new((t.split_whitespace().map(String::from).collect(), 0)))),
                    ("FixedHttpClient", Some(Value::Str(t))) => {
                        self.caps.webclient = Some(t.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.to_string(), v.replace("\\n", "\n"))).collect())
                    }
                    ("FixedProcess", Some(Value::Str(t))) => {
                        self.caps.process = Some(t.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.to_string(), v.replace("\\n", "\n"))).collect())
                    }
                    ("MemLog", _) => self.caps.logs = Some(Arc::new(Mutex::new(Vec::new()))),
                    ("FixedStdin", Some(Value::Str(t))) => self.caps.stdin = Some(t.clone()),
                    ("FixedConfig", Some(Value::Str(t))) => *self.caps.config.lock().unwrap_or_else(|e| e.into_inner()) = Some(ConfigStore::fixed(t)),
                    ("FixedEnv", Some(Value::Str(t))) => {
                        self.caps.env = Some(t.split_whitespace().filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect())
                    }
                    // MemConfig: the store stays empty so `config_load` can fill it
                    ("MemConfig", _) => {}
                    ("MemState", _) => self.caps.state.lock().unwrap_or_else(|e| e.into_inner()).clear(),
                    ("MemHttp", _) => self.caps.http = true,
                    ("MemNet", _) => self.caps.net = true,
                    ("MemFs", _) => self.caps.fs = Some(Arc::new(Mutex::new(HashMap::new()))),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Starts `name(args)` on its own thread with the same bindings and a shared view of the capabilities.
    pub(super) fn spawn(&mut self, name: &str, args: Vec<Value>) -> R {
        let prog = self.prog.clone().ok_or_else(|| Ctl::Fail(ErrorKind::Internal, "`spawn` needs a running program".into()))?;
        let (bindings, caps, name) = (self.bindings.clone(), self.caps.clone(), name.to_string());
        let handle = std::thread::spawn(move || -> Result<Value, RtError> {
            let mut it = Interp::new(&prog, caps.host);
            it.prog = Some(prog.clone());
            it.bindings = bindings;
            it.caps = caps;
            it.call(&name, args).map_err(RtError::from)
        });
        let task = TaskRef(Arc::new(Mutex::new(Some(handle))));
        self.scopes.last_mut().ok_or_else(|| Ctl::Fail(ErrorKind::Internal, "`spawn` outside a `scope`".into()))?.push(task.clone());
        Ok(Value::Task(task))
    }

    fn site(&self, pos: Pos) -> Site {
        let (function, file) = self.frames.last().map_or(("<test>".to_string(), String::new()), |f| (f.name.clone(), self.fn_file(f)));
        Site { function, file, line: pos.line, col: pos.col }
    }

    /// The file declaring `f`. Runs only when a site is recorded. Empty when not found.
    fn fn_file(&self, f: &FnDecl) -> String {
        let found = |fi: &&SourceFile| fi.items.iter().any(|i| match i {
            Item::Fn(g) => std::ptr::eq(g, f),
            Item::Implementation(m) => m.fns.iter().any(|g| std::ptr::eq(g, f)),
            _ => false,
        });
        self.files.iter().find(found).map(|fi| fi.name.clone()).unwrap_or_default()
    }

    /// A builtin returned `Err(payload)` at `pos`: start a trail there. A user function's `Err` already has one.
    pub(super) fn note_err(&mut self, callee: &str, pos: Pos, payload: &Value) {
        if self.user_fn(callee).is_ok() {
            return;
        }
        let origin = self.site(pos);
        self.trail = Some(Trail { payload: payload.clone(), origin, propagated: vec![] });
    }

    /// `?` propagates `Err(payload)` at `pos`.
    pub(super) fn hop(&mut self, payload: &Value, pos: Pos) {
        if self.trail.as_ref().is_some_and(|t| t.payload == *payload) {
            let s = self.site(pos);
            if let Some(t) = self.trail.as_mut().filter(|t| t.propagated.len() < MAX_HOPS) {
                t.propagated.push(s);
            }
        } else {
            self.trail = None;
        }
    }

    /// The trail of `v` when it is an `Err` whose payload is the one the trail describes.
    pub(crate) fn trail_for(&self, v: &Value) -> Option<(Site, Vec<Site>)> {
        let Value::ErrV(p) = v else { return None };
        self.trail.as_ref().filter(|t| t.payload == **p).map(|t| (t.origin.clone(), t.propagated.clone()))
    }

    /// Number of parameters of `Contract.op` (through its binding) or of a free fn, if it exists.
    pub(super) fn arity(&self, name: &str) -> Option<usize> {
        match name.split_once('.').filter(|_| !self.fns.contains_key(name)) {
            Some((contract, op)) => self.impls.get(self.bindings.get(contract)?.as_str())?.fns.iter().find(|f| f.name == op).map(|f| f.params.len()),
            None => self.fns.get(name).map(|f| f.params.len()),
        }
    }
}
