use crate::layers::*;
use crate::graph;
use crate::lint;
use crate::ty::*;
use nerva_diagnostics::{sort, Diagnostic};
use nerva_parser::*;
use crate::refs::{Refs, Site};
use std::collections::{HashMap, HashSet};

mod app;
mod body;
mod call;
mod class;
mod decls;
mod expr;
mod fn_arg;
mod pattern;
mod record;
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

/// A field of a class (RFC-035): the type, who may touch it, whether it can be assigned, and whether it has an initialiser.
#[derive(Clone)]
struct FieldInfo {
    owner: String, // the class that declares it
    name: String,
    ty: Ty,
    visibility: Visibility,
    readonly: bool,
    init: bool,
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
    enums: HashMap<String, Vec<String>>, // fieldless enum -> variants in declaration order (RFC-036)
    variants: HashMap<String, String>,   // variant -> its enum
    variant_payload: HashMap<String, Vec<TypeRef>>, // variant -> the types of the values it carries
    type_module: HashMap<String, String>,
    records: HashMap<String, Vec<(String, Ty)>>,
    parents: HashMap<String, String>, // class -> its parent (`extends`)
    fn_instance: HashSet<String>,     // `Class.fn` whose first parameter is `self`
    fn_params: HashMap<String, Vec<String>>, // `Class.fn` to its parameter names, for the route binding (E0631)
    class_fields: HashMap<String, Vec<FieldInfo>>, // classes with fields: their instances are shared references
    module: String,
    imports: Vec<String>,
    fns: HashMap<String, Sig>,
    contracts: HashMap<String, ContractInfo>,
    impls: HashMap<String, ImplInfo>,
    scopes: Vec<HashMap<String, Ty>>,
    ctx: Ctx,
    task_scopes: usize, // how many `scope` blocks enclose the code being checked
    read_locks: usize,  // how many `with read` blocks enclose the code being checked
    refs: Refs,
    in_fn: String,                // the function or test being checked, for the reference table
    classes: HashSet<String>,     // plain classes (those that satisfy nothing have no declaration item after lowering)
    apps: HashSet<String>,
    rejected: HashSet<String>,    // built-in names a program tried to redefine (E0103 already explains them)
    arg_names: Option<(Vec<String>, Vec<Pos>)>, // written argument names of the call being checked (rename edits them)
    callee_at: Option<Pos>,       // the callee token of the `spawn` being checked
    self_sites: Vec<Pos>,         // where the current function wrote `self.f`
    kinds: HashMap<String, DeclKind>, // usecases by class name (RFC-038); plain classes are absent
    starts: HashSet<String>,      // the functions named by an application's `start`
    external_modules: HashSet<String>, // modules of packages and the prelude
    tparams: Vec<String>,              // type parameters in scope: the function or record being declared or checked (RFC-059)
    generics: HashMap<String, Vec<String>>, // generic record -> its type parameters
}

pub fn check(p: &Program) -> Vec<Diagnostic> {
    check_refs(p).0
}

/// `check`, and the reference table the checker recorded on the way (RFC-029).
pub fn check_refs(p: &Program) -> (Vec<Diagnostic>, Refs) {
    set_parents(HashMap::new());
    let mut c = Ck {
        diags: vec![],
        file: String::new(),
        external: false,
        types: HashMap::new(),
        enums: HashMap::new(),
        variants: HashMap::new(),
        variant_payload: HashMap::new(),
        type_module: HashMap::new(),
        records: HashMap::new(),
        parents: HashMap::new(),
        fn_instance: HashSet::new(),
        fn_params: HashMap::new(),
        class_fields: HashMap::new(),
        module: String::new(),
        imports: vec![],
        fns: HashMap::new(),
        contracts: HashMap::new(),
        impls: HashMap::new(),
        scopes: vec![],
        ctx: Ctx::Test { bound: vec![], target: None },
        task_scopes: 0,
        read_locks: 0,
        refs: Refs::default(),
        in_fn: String::new(),
        classes: p.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Fn(d) = i { d.name.split_once('.').map(|(c, _)| c.to_string()) } else { None }).collect(),
        apps: p.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Application(a) = i { Some(a.name.clone()) } else { None }).collect(),
        arg_names: None,
        callee_at: None,
        self_sites: vec![],
        rejected: HashSet::new(),
        kinds: p.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Class(c) = i { Some((c.name.clone(), c.kind)) } else { None }).collect(),
        starts: p.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Application(a) = i { a.start_fn() } else { None }).collect(),
        external_modules: p.files.iter().filter(|f| f.external).map(|f| module_of(&f.name)).collect(),
        tparams: vec![],
        generics: HashMap::new(),
    };
    c.declare(p);
    for (name, kind) in c.kinds.clone().iter().filter(|(_, k)| !k.is_class()) {
        // an infra is an implementation (`impl:`), plus a class when it has private helpers
        for key in [format!("class:{name}"), format!("impl:{name}")] {
            if let Some(d) = c.refs.decls.get_mut(&key) {
                d.decl_kind = Some(kind.keyword());
            }
        }
    }
    c.check_imports(p);
    for f in &p.files {
        c.set_file(f);
        for item in &f.items {
            match item {
                Item::Fn(d) => c.check_fn(d),
                Item::Test(t) => {
                    c.in_fn = format!("test \"{}\"", t.name);
                    if let (Some(target), Some(at)) = (&t.target, t.target_pos) {
                        c.use_type(target, at, "test_target");
                    }
                    c.ctx = Ctx::Test { bound: vec![], target: t.target.clone() };
                    c.scopes = vec![HashMap::new()];
                    c.block(&t.body);
                    if let (Some(func), Some(class)) = (&t.func, &t.target) {
                        let known = c.fns.contains_key(&format!("{class}.{func}")) || c.impls.get(class).is_some_and(|i| i.fns.contains_key(func));
                        if let Some(at) = t.func_pos {
                            c.use_test_fn(class, func, at);
                        }
                        if !known && !c.external {
                            c.push(c.d("E0405", t.pos, format!("test fn `{func}` is not a function of `{class}`")).symbol(func));
                        }
                    }
                }
                Item::Implementation(i) => {
                    for f in &i.fns {
                        c.in_fn = format!("{}.{}", i.name, f.name);
                        if let Some(sig) = c.impls.get(&i.name).and_then(|ii| ii.fns.get(&f.name)).cloned() {
                            c.check_fn_sig(f, sig, i.name.clone());
                        }
                    }
                }
                Item::Application(a) => c.check_app(a, p),
                Item::Record(r) => c.check_class_inits(r),
                Item::Type(_) | Item::Import(_) | Item::Contract(_) | Item::Class(_) | Item::TestFor(_) => {}
            }
        }
    }
    c.diags.extend(lint::lint(p));
    sort(&mut c.diags);
    c.refs.finish();
    (c.diags, c.refs)
}
