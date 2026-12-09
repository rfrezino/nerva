use crate::layers::*;
use crate::graph;
use crate::lint;
use crate::ty::*;
use nerva_diagnostics::{sort, Diagnostic};
use nerva_parser::*;
use std::collections::HashMap;

mod app;
mod body;
mod call;
mod decls;
mod expr;
mod pattern;
mod scope;

#[derive(Clone)]
struct ContractInfo {
    module: String,
    ops: HashMap<String, Sig>,
}

#[derive(Clone)]
struct ImplInfo {
    module: String,
    contracts: Vec<String>,
    fns: HashMap<String, Sig>,
}

#[derive(Clone)]
enum Ctx {
    Fn { name: String, class: String, needs: Vec<String>, ret: Ty },
    Test { bound: Vec<String>, target: Option<String> },
}

struct Ck {
    diags: Vec<Diagnostic>,
    file: String,
    external: bool, // the current file is a package or the prelude, not the app's own
    types: HashMap<String, Ty>, // newtype name -> inner
    type_module: HashMap<String, String>,
    records: HashMap<String, Vec<(String, Ty)>>,
    module: String,
    imports: Vec<String>,
    fns: HashMap<String, Sig>,
    contracts: HashMap<String, ContractInfo>,
    impls: HashMap<String, ImplInfo>,
    scopes: Vec<HashMap<String, Ty>>,
    ctx: Ctx,
    task_scopes: usize, // how many `scope` blocks enclose the code being checked
    read_locks: usize,  // how many `with read` blocks enclose the code being checked
}

pub fn check(p: &Program) -> Vec<Diagnostic> {
    let mut c = Ck {
        diags: vec![],
        file: String::new(),
        external: false,
        types: HashMap::new(),
        type_module: HashMap::new(),
        records: HashMap::new(),
        module: String::new(),
        imports: vec![],
        fns: HashMap::new(),
        contracts: HashMap::new(),
        impls: HashMap::new(),
        scopes: vec![],
        ctx: Ctx::Test { bound: vec![], target: None },
        task_scopes: 0,
        read_locks: 0,
    };
    c.declare(p);
    c.check_imports(p);
    for f in &p.files {
        c.set_file(f);
        for item in &f.items {
            match item {
                Item::Fn(d) => c.check_fn(d),
                Item::Test(t) => {
                    c.ctx = Ctx::Test { bound: vec![], target: t.target.clone() };
                    c.scopes = vec![HashMap::new()];
                    c.block(&t.body);
                    if let (Some(func), Some(class)) = (&t.func, &t.target) {
                        let known = c.fns.contains_key(&format!("{class}.{func}")) || c.impls.get(class).is_some_and(|i| i.fns.contains_key(func));
                        if !known && !c.external {
                            c.push(c.d("E0405", t.pos, format!("test fn `{func}` is not a function of `{class}`")).symbol(func));
                        }
                    }
                }
                Item::Implementation(i) => {
                    for f in &i.fns {
                        if let Some(sig) = c.impls.get(&i.name).and_then(|ii| ii.fns.get(&f.name)).cloned() {
                            c.check_fn_sig(f, sig, i.name.clone());
                        }
                    }
                }
                Item::Application(a) => c.check_app(a, p),
                Item::Type(_) | Item::Import(_) | Item::Contract(_) | Item::Record(_) | Item::Class(_) | Item::TestFor(_) => {}
            }
        }
    }
    c.diags.extend(lint::lint(p));
    sort(&mut c.diags);
    c.diags
}
