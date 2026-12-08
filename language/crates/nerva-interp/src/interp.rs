use crate::ffi::call_foreign;
use crate::ops::{binary, dec_norm};
use crate::pattern::pat_match;
use crate::run::{join_task, join_task_if_running};
use crate::s3;
use crate::value::*;
use nerva_parser::*;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, RwLock};

mod call;
mod eval;
mod fs;
pub(crate) mod io;
mod serve;
mod text;

#[derive(Default, Clone)]
struct Caps {
    clock: Option<i64>,
    fs: Option<Arc<Mutex<HashMap<String, String>>>>, // in-memory filesystem when a test binds MemFs; shared by tasks
    args: Option<Vec<String>>, // FixedArgs
    stdin: Option<String>,     // FixedStdin
    host: bool, // `run` uses the real machine; tests only see what they bind
}

pub(crate) struct Interp<'a> {
    pub(crate) fns: HashMap<&'a str, &'a FnDecl>,
    newtypes: HashSet<&'a str>,
    impls: HashMap<&'a str, &'a ImplDecl>,
    records: HashMap<&'a str, &'a RecordDecl>,
    pub(crate) bindings: HashMap<String, String>, // contract -> implementation, from `bind` in a test or application
    env: Vec<HashMap<String, Value>>,
    caps: Caps,
    depth: usize,
    pub(crate) max_depth: usize, // call-depth cap; the real stack behind it is sized by `run::on_big_stack`
    pub(crate) prog: Option<Arc<Program>>, // set so `spawn` can hand the program to a new thread
    scopes: Vec<Vec<TaskRef>>,  // tasks started in each open `scope`
}

pub(crate) fn items(p: &Program) -> impl Iterator<Item = &Item> {
    p.files.iter().flat_map(|f| &f.items)
}

impl<'a> Interp<'a> {
    pub(crate) fn new(p: &'a Program, host: bool) -> Self {
        let mut fns = HashMap::new();
        let mut newtypes = HashSet::new();
        let mut impls = HashMap::new();
        let mut records = HashMap::new();
        for i in items(p) {
            match i {
                Item::Implementation(m) => {
                    impls.insert(m.name.as_str(), m);
                }
                Item::Fn(f) => {
                    fns.insert(f.name.as_str(), f);
                }
                Item::Type(t) => {
                    newtypes.insert(t.name.as_str());
                }
                Item::Record(r) => {
                    records.insert(r.name.as_str(), r);
                }
                Item::Test(_) | Item::Import(_) | Item::Contract(_) | Item::Application(_) | Item::Class(_) | Item::TestFor(_) => {}
            }
        }
        Interp { fns, newtypes, impls, records, bindings: HashMap::new(), env: vec![HashMap::new()], caps: Caps { host, ..Caps::default() }, depth: 0, max_depth: 1000, prog: None, scopes: vec![] }
    }

    pub(super) fn block(&mut self, b: &Block) -> R {
        self.env.push(HashMap::new());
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

    /// `block`, but the tail expression may come back as `Ctl::Tail` (see `eval_tail`).
    pub(super) fn block_tail(&mut self, b: &Block) -> R {
        self.env.push(HashMap::new());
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
        match s {
            Stmt::Let { name, value, .. } => {
                let v = self.eval(value)?;
                self.env.last_mut().unwrap().insert(name.clone(), v);
            }
            Stmt::Expr { expr } => {
                self.eval(expr)?;
            }
            Stmt::Assert { pos, expr } => {
                if self.eval(expr)? != Value::Bool(true) {
                    return Err(Ctl::Fail(format!("assertion failed at {}:{}", pos.line, pos.col)));
                }
            }
            Stmt::For { var, iter, body, .. } => {
                let Value::List(items) = self.eval(iter)? else { return Err(Ctl::Fail("`for` needs a list".into())) };
                for item in items.iter().cloned() {
                    self.env.push(HashMap::from([(var.clone(), item)]));
                    let r = self.block(body);
                    self.env.pop();
                    r?;
                }
            }
            Stmt::Bind { cap, provider, .. } if self.impls.contains_key(provider.as_str()) => {
                self.bindings.insert(cap.clone(), provider.clone());
            }
            Stmt::Bind { provider, args, .. } => {
                let vs = args.iter().map(|a| self.eval(a)).collect::<Result<Vec<_>, _>>()?;
                match (provider.as_str(), vs.first()) {
                    ("FixedClock", Some(Value::Int(n))) => self.caps.clock = Some(*n),
                    ("FixedArgs", Some(Value::Str(a))) => self.caps.args = Some(a.split_whitespace().map(String::from).collect()),
                    ("FixedStdin", Some(Value::Str(t))) => self.caps.stdin = Some(t.clone()),
                    ("MemFs", _) => self.caps.fs = Some(Arc::new(Mutex::new(HashMap::new()))),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Starts `name(args)` on its own thread with the same bindings and a shared view of the capabilities.
    pub(super) fn spawn(&mut self, name: &str, args: Vec<Value>) -> R {
        let prog = self.prog.clone().ok_or_else(|| Ctl::Fail("`spawn` needs a running program".into()))?;
        let (bindings, caps, name) = (self.bindings.clone(), self.caps.clone(), name.to_string());
        let handle = std::thread::spawn(move || {
            let mut it = Interp::new(&prog, caps.host);
            it.prog = Some(prog.clone());
            it.bindings = bindings;
            it.caps = caps;
            it.call(&name, args)
        });
        let task = TaskRef(Arc::new(Mutex::new(Some(handle))));
        self.scopes.last_mut().ok_or_else(|| Ctl::Fail("`spawn` outside a `scope`".into()))?.push(task.clone());
        Ok(Value::Task(task))
    }

    /// Number of parameters of `Contract.op` (through its binding) or of a free fn, if it exists.
    pub(super) fn arity(&self, name: &str) -> Option<usize> {
        match name.split_once('.').filter(|_| !self.fns.contains_key(name)) {
            Some((contract, op)) => self.impls.get(self.bindings.get(contract)?.as_str())?.fns.iter().find(|f| f.name == op).map(|f| f.params.len()),
            None => self.fns.get(name).map(|f| f.params.len()),
        }
    }
}
