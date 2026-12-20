//! Generates Rust from a checked, lowered Nerva program (RFC-014, spike). The dynamic `Value` is kept everywhere, so every
//! operation is a call into `nerva-runtime`, the code the interpreter runs too. Only a small subset is supported; anything
//! else is `Unsupported("<construct> at file:line:col")`, never wrong code.
//!
//! Shortcuts of the spike: no tail-call elimination (the program runs on a 1 GiB stack instead), no capabilities beyond
//! `print`, no classes with fields, enums, `match`, `?`, tasks or generics.
mod prims;

use nerva_parser::*;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// The Cargo project to build: `Cargo.toml` and `src/main.rs`.
pub struct Project {
    pub cargo_toml: String,
    pub main_rs: String,
}

#[derive(Debug, PartialEq)]
pub struct Unsupported(pub String);

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "not supported by the Rust backend yet: {}", self.0)
    }
}

type G<T> = Result<T, Unsupported>;

/// Built-ins of `nerva_runtime::core::builtin` the spike may call.
const BUILTINS: &[&str] = &["to_text", "range", "count", "mutex", "rwlock", "join", "to_decimal", "decimal_to_text", "to_integer", "contains", "std_starts_with", "std_remove_prefix", "std_split_text", "std_join_text", "std_list_get_or", "sql_text", "column"];

/// `runtime_path` is the directory of the `nerva-runtime` crate the generated project depends on.
pub fn generate(p: &Program, runtime_path: &str) -> G<Project> {
    let mut g = Gen { file: String::new(), fns: HashMap::new(), decls: HashMap::new(), records: HashMap::new(), classes: HashMap::new(), webclient: false, json_decode: false, tail_mode: false, emitted_tail: false, tail_targets: std::collections::BTreeSet::new(), tail_capable: HashSet::new(), int_fns: HashSet::new(), dyn_fns: std::collections::BTreeSet::new(), rec_types: vec![], alias_types: vec![], enum_types: vec![], variants: HashSet::new(), aliases: HashSet::new(), binds: HashMap::new(), impls_of: HashMap::new(), pending: vec![], seen: HashSet::new(), locals: vec![], n: 0 };
    let mut start: Option<String> = None;
    for f in &p.files {
        // the std library is external: its items are registered, and only what a program reaches is generated (and checked)
        let own = !f.external;
        for i in &f.items {
            match i {
                Item::Fn(d) => g.declare(&d.name, d, &f.name),
                Item::Record(r) if r.class.is_none() => {
                    g.records.insert(r.name.clone(), r.fields.iter().map(|x| x.name.clone()).collect());
                    g.rec_types.push((r.name.clone(), r.fields.iter().map(|x| (x.name.clone(), x.ty.clone())).collect()));
                }
                Item::Record(r) => {
                    g.classes.insert(r.name.clone(), (r.extends.clone(), r.class.clone().unwrap_or_default()));
                }
                Item::Type(t) => match &t.body {
                    TypeBody::Enum { variants } => {
                        g.variants.extend(variants.iter().map(|v| v.name.clone()));
                        g.enum_types.push((t.name.clone(), variants.iter().map(|v| v.name.clone()).collect()));
                    }
                    // a newtype is its inner value at run time
                    TypeBody::Alias { inner } => {
                        g.aliases.insert(t.name.clone());
                        g.alias_types.push((t.name.clone(), inner.clone()));
                    }
                },
                // a contract is only a name for the bound implementation, resolved at generation time
                Item::Implementation(im) => {
                    for c in &im.contracts {
                        g.impls_of.entry(c.name.clone()).or_default().push(im.name.clone());
                    }
                    for d in &im.fns {
                        g.declare(&format!("{}.{}", im.name, d.name), d, &f.name);
                    }
                }
                Item::Application(a) if own => {
                    g.binds.extend(a.binds.iter().map(|b| (b.contract.clone(), b.implementation.clone())));
                    start = start.or_else(|| a.start_fn());
                }
                Item::Class(c) if own && (c.kind == DeclKind::Class || c.members.iter().any(|m| matches!(m, Member::Field(_)))) => return Err(g.at(&f.name, c.pos, "a class")),
                Item::TestFor(t) if own => return Err(g.at(&f.name, t.pos, "a test group")),
                // contracts, imports, tests, and usecase/host/infra declarations (their functions are separate items)
                _ => {}
            }
        }
    }
    let entry_name = match start {
        Some(s) => s,
        None => match entry_candidates(p).into_iter().next() {
            Some((_, d)) => d.name.clone(),
            None => return Err(Unsupported("a program with no `main`".into())),
        },
    };
    if !g.decls.contains_key(&entry_name) {
        return Err(Unsupported(format!("the start function `{entry_name}`")));
    }
    g.int_fns = int_candidates(&g.decls);
    g.need(&entry_name);
    let mut out = String::new();
    while let Some(name) = g.pending.pop() {
        let (d, file) = g.decls[&name].clone();
        g.file = file;
        out += &g.function(&FnDecl { name, ..d })?;
    }
    let mut out = out;
    for n in &g.tail_targets {
        if !g.tail_capable.contains(n) {
            let arity = g.fns[n];
            let pass: Vec<String> = (0..arity).map(|i| format!("__a[{i}].clone()")).collect();
            out += &format!("fn {}(__a: Vec<Value>) -> Result<core::Step, RtError> {{\n    Ok(core::Step::Done({}({})?))\n}}\n\n", tmangle(n), mangle(n), pass.join(", "));
        }
    }
    let out = if g.json_decode { out + &g.types_table() } else { out };
    let out = out + &g.dyn_table();
    let main_rs = format!(
        "#![allow(unused, non_snake_case)]\nuse nerva_runtime::core;\nuse nerva_runtime::task;\nuse nerva_runtime::ops::{{binary, Op}};\nuse nerva_runtime::{{ErrorKind, RtError, Value, R}};\n\n{out}\n\
         fn main() {{\n    nerva_runtime::host::set_args(std::env::args().skip(1).collect());\n    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(|| match {}() {{\n        Ok(Value::ErrV(e)) => {{ eprintln!(\"main returned an error: {{e:?}}\"); 1 }}\n        Ok(_) => 0,\n        Err(e) => {{ eprintln!(\"runtime error[{{}}]: {{}}\", e.kind.as_str(), e.message); 1 }}\n    }}).unwrap().join().unwrap();\n    std::process::exit(code);\n}}\n",
        mangle(&entry_name)
    );
    let features = if g.webclient { ", features = [\"webclient\"]" } else { "" };
    let cargo_toml = format!(
        "[package]\nname = \"nerva-app\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[dependencies]\nnerva-runtime = {{ path = {runtime_path:?}{features} }}\n\n[profile.release]\nopt-level = 3\ncodegen-units = 1\npanic = \"abort\"\n\n[workspace]\n"
    );
    Ok(Project { cargo_toml, main_rs })
}

fn stmt_pos(s: &Stmt) -> Pos {
    match s {
        Stmt::Let { pos, .. } | Stmt::Assert { pos, .. } | Stmt::For { pos, .. } | Stmt::Defer { pos, .. } | Stmt::Continue { pos } | Stmt::Break { pos } | Stmt::Assign { pos, .. } | Stmt::Bind { pos, .. } | Stmt::Return { pos, .. } | Stmt::When { pos, .. } => *pos,
        Stmt::Expr { expr } => expr.pos,
    }
}

/// The Nerva position (`file:line:col`) a line of the generated `main.rs` came from: the nearest `// nerva:` marker above it.
/// `line` counts from 1, as rustc does.
pub fn locate(main_rs: &str, line: usize) -> Option<String> {
    main_rs.lines().take(line).collect::<Vec<_>>().iter().rev().find_map(|l| l.strip_prefix("// nerva: ")).map(str::to_string)
}

fn imangle(name: &str) -> String {
    format!("i_{}", name.replace('.', "_"))
}

/// Typed integers: the functions whose parameters and result are `integer` and whose body is only `let`s, `+ - *`,
/// comparisons, `and`/`or`, `if` and calls of other such functions. They compile to plain `i64` Rust (`i_*`), with the
/// usual `f_*` wrapper for callers that hold a `Value`. A function that tail-calls stays on the trampoline (its
/// recursion must not grow the stack), so it and its callers are not candidates.
fn int_candidates(decls: &HashMap<String, (FnDecl, String)>) -> HashSet<String> {
    let int = |t: &TypeRef| t.name == "integer" && t.args.is_empty();
    let mut cands: HashSet<String> = decls
        .iter()
        .filter(|(_, (d, _))| d.foreign.is_none() && d.type_params.is_empty() && d.needs.is_empty() && d.params.iter().all(|p| int(&p.ty)) && d.ret.as_ref().is_some_and(int))
        .map(|(n, _)| n.clone())
        .collect();
    loop {
        let keep: HashSet<String> = cands.iter().filter(|n| int_block_ok(&decls[*n].0.body, &mut decls[*n].0.params.iter().map(|p| p.name.clone()).collect(), &cands, decls, true)).cloned().collect();
        if keep.len() == cands.len() {
            return keep;
        }
        cands = keep;
    }
}

fn int_block_ok(b: &Block, locals: &mut Vec<String>, cands: &HashSet<String>, decls: &HashMap<String, (FnDecl, String)>, tail: bool) -> bool {
    let depth = locals.len();
    let mut ok = true;
    for s in &b.stmts {
        match s {
            Stmt::Let { name, value, mutable: false, .. } => {
                // a `bool` is not an `i64`
                ok &= !matches!(&value.kind, ExprKind::Bool { .. } | ExprKind::Binary { op: BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge | BinOp::And | BinOp::Or, .. });
                ok &= int_expr_ok(value, locals, cands, decls, false);
                locals.push(name.clone());
            }
            _ => ok = false,
        }
    }
    ok &= b.tail.as_ref().is_some_and(|t| int_expr_ok(t, locals, cands, decls, tail));
    locals.truncate(depth);
    ok
}

fn int_expr_ok(e: &Expr, locals: &mut Vec<String>, cands: &HashSet<String>, decls: &HashMap<String, (FnDecl, String)>, tail: bool) -> bool {
    match &e.kind {
        ExprKind::Int { .. } | ExprKind::Bool { .. } => true,
        ExprKind::Var { name } => locals.contains(name),
        ExprKind::Binary { op: BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge | BinOp::And | BinOp::Or, left, right } => {
            int_expr_ok(left, locals, cands, decls, false) && int_expr_ok(right, locals, cands, decls, false)
        }
        ExprKind::If { cond, then, els } => int_expr_ok(cond, locals, cands, decls, false) && int_block_ok(then, locals, cands, decls, tail) && int_block_ok(els, locals, cands, decls, tail),
        // a call in tail position is a tail call: the trampoline form keeps it from growing the stack
        ExprKind::Call { callee, args, .. } => !tail && cands.contains(callee) && args.len() == decls[callee].0.params.len() && args.iter().all(|a| int_expr_ok(a, locals, cands, decls, false)),
        _ => false,
    }
}

fn tmangle(name: &str) -> String {
    format!("t_{}", name.replace('.', "_"))
}

fn mangle(name: &str) -> String {
    format!("f_{}", name.replace('.', "_"))
}

struct Gen {
    /// Functions over `integer` only that compile to plain `i64` Rust (see `int_candidates`).
    int_fns: HashSet<String>,
    file: String,
    /// Arity of every function (user, implementation and std).
    fns: HashMap<String, usize>,
    /// The declaration and file of each function, for generating it when it is first called.
    decls: HashMap<String, (FnDecl, String)>,
    records: HashMap<String, Vec<String>>,
    variants: HashSet<String>,
    aliases: HashSet<String>,
    binds: HashMap<String, String>,
    /// Contract name to the implementations that satisfy it.
    impls_of: HashMap<String, Vec<String>>,
    /// Classes with fields: the parent and the class's own field declarations.
    classes: HashMap<String, (Option<String>, Vec<FieldDecl>)>,
    /// The program decodes typed JSON, so `main.rs` carries its types table.
    json_decode: bool,
    /// Generating a function body in tail form: it returns `core::Step`, so a tail call to a user function does not grow the stack.
    tail_mode: bool,
    emitted_tail: bool,
    /// Functions that are tail-called (they need a `t_` entry), and those whose own body is in tail form.
    tail_targets: std::collections::BTreeSet<String>,
    tail_capable: HashSet<String>,
    /// Functions called by name at run time (a sort key, a route handler): `__dyn_call` and `__sig` cover them.
    dyn_fns: std::collections::BTreeSet<String>,
    rec_types: Vec<(String, Vec<(String, TypeRef)>)>,
    alias_types: Vec<(String, TypeRef)>,
    enum_types: Vec<(String, Vec<String>)>,
    /// The program calls the HTTP client, so the runtime is built with its `webclient` feature.
    webclient: bool,
    pending: Vec<String>,
    seen: HashSet<String>,
    locals: Vec<String>,
    n: usize,
}

impl Gen {
    fn declare(&mut self, name: &str, d: &FnDecl, file: &str) {
        self.fns.insert(name.to_string(), d.params.len());
        self.decls.insert(name.to_string(), (d.clone(), file.to_string()));
    }

    /// `Class.f` as the function that runs: the class's own, else the nearest ancestor's (`extends`).
    fn lookup(&self, class: &str, f: &str) -> Option<String> {
        let mut cur = Some(class.to_string());
        for _ in 0..64 {
            let c = cur?;
            let name = format!("{c}.{f}");
            if self.fns.contains_key(&name) {
                return Some(name);
            }
            cur = self.classes.get(&c)?.0.clone();
        }
        None
    }

    /// The field declarations of a class, ancestors first.
    fn chain(&self, class: &str) -> Vec<FieldDecl> {
        let mut parts = vec![];
        let mut cur = Some(class.to_string());
        for _ in 0..64 {
            let Some((parent, own)) = cur.and_then(|c| self.classes.get(&c)) else { break };
            parts.push(own.clone());
            cur = parent.clone();
        }
        parts.into_iter().rev().flatten().collect()
    }

    /// `recv.f(args)` on an instance: the class is known only at run time, so every class that has `f` is a candidate.
    fn method(&mut self, e: &Expr, recv: String, f: &str, args: &[Expr]) -> G<String> {
        let mut vals = vec!["__o.clone()".to_string()];
        let mut lets = String::new();
        for (i, a) in args.iter().enumerate() {
            lets += &format!("let __m{i} = {};\n", self.expr(a)?);
            vals.push(format!("__m{i}"));
        }
        let mut classes: Vec<String> = self.classes.keys().cloned().collect();
        classes.sort();
        let mut arms = String::new();
        for c in classes {
            if let Some(target) = self.lookup(&c, f) {
                if self.fns[&target] != vals.len() {
                    return Err(self.no(e.pos, &format!("a call of `{target}` with {} arguments", vals.len() - 1)));
                }
                self.need(&target);
                arms += &format!("{c:?} => {}({})?,\n", mangle(&target), vals.join(", "));
            }
        }
        if arms.is_empty() {
            return Err(self.no(e.pos, &format!("a call of `.{f}` that no class defines")));
        }
        Ok(format!("{{\nlet __o = {recv};\n{lets}match core::class_of(&__o)?.as_str() {{\n{arms}_ => return Err(RtError::new(ErrorKind::Internal, \"no method `{f}`\".into())),\n}}\n}}"))
    }

    /// `__types()`: the program's newtypes, enums and plain records for the runtime's typed JSON decoder.
    fn types_table(&self) -> String {
        fn ty(t: &TypeRef) -> String {
            format!("Ty::new({:?}, vec![{}])", t.name, t.args.iter().map(ty).collect::<Vec<_>>().join(", "))
        }
        let mut s = String::from("fn __types() -> &'static nerva_runtime::jsontypes::Types {\n    use nerva_runtime::jsontypes::{Ty, Types};\n    static T: std::sync::OnceLock<Types> = std::sync::OnceLock::new();\n    T.get_or_init(|| {\n        let mut t = Types::default();\n");
        for (n, inner) in &self.alias_types {
            s += &format!("        t.aliases.insert({n:?}.to_string(), {});\n", ty(inner));
        }
        for (n, vs) in &self.enum_types {
            s += &format!("        t.enums.insert({n:?}.to_string(), vec![{}]);\n", vs.iter().map(|v| format!("{v:?}.to_string()")).collect::<Vec<_>>().join(", "));
        }
        for (n, fs) in &self.rec_types {
            s += &format!("        t.records.insert({n:?}.to_string(), vec![{}]);\n", fs.iter().map(|(f, t)| format!("({f:?}.to_string(), {})", ty(t))).collect::<Vec<_>>().join(", "));
        }
        s + "        t\n    })\n}\n\n"
    }

    /// `__dyn_call(name, args)` and `__sig(name)`: the functions that are called by name, with their parameter types.
    fn dyn_table(&self) -> String {
        fn ty(t: &TypeRef) -> String {
            format!("Ty::new({:?}, vec![{}])", t.name, t.args.iter().map(ty).collect::<Vec<_>>().join(", "))
        }
        let (mut call, mut sig) = (String::new(), String::new());
        for n in &self.dyn_fns {
            let d = &self.decls[n].0;
            let args: Vec<String> = (0..d.params.len()).map(|i| format!("__a[{i}].clone()")).collect();
            call += &format!("        {n:?} => {}({}),\n", mangle(n), args.join(", "));
            sig += &format!("        {n:?} => Some(vec![{}]),\n", d.params.iter().map(|p| format!("({:?}.to_string(), {})", p.name, ty(&p.ty))).collect::<Vec<_>>().join(", "));
        }
        format!("fn __dyn_call(__n: &str, __a: Vec<Value>) -> R {{\n    match __n {{\n{call}        _ => Err(RtError::new(ErrorKind::Internal, format!(\"no function `{{__n}}` to call by name\"))),\n    }}\n}}\n\nfn __sig(__n: &str) -> Option<Vec<(String, nerva_runtime::jsontypes::Ty)>> {{\n    use nerva_runtime::jsontypes::Ty;\n    match __n {{\n{sig}        _ => None,\n    }}\n}}\n\n")
    }

    /// Queues a function to be generated (once).
    fn need(&mut self, name: &str) {
        if self.seen.insert(name.to_string()) {
            self.pending.push(name.to_string());
        }
    }

    /// `Contract.op` as the implementation that runs: the one the composition binds, else the std default `Std<Contract>`,
    /// else the only implementation there is.
    fn resolve(&self, callee: &str) -> Option<String> {
        let (c, op) = callee.split_once('.')?;
        let imp = match self.binds.get(c) {
            Some(i) => i.clone(),
            None => {
                let all = self.impls_of.get(c)?;
                let std = format!("Std{c}");
                if all.contains(&std) { std } else if all.len() == 1 { all[0].clone() } else { return None }
            }
        };
        Some(format!("{imp}.{op}"))
    }

    fn at(&self, file: &str, pos: Pos, what: &str) -> Unsupported {
        Unsupported(format!("{what} at {file}:{}:{}", pos.line, pos.col))
    }

    fn no(&self, pos: Pos, what: &str) -> Unsupported {
        self.at(&self.file, pos, what)
    }

    /// A comment naming the Nerva position the next Rust lines come from (`locate` reads it back from a rustc error).
    fn mark(&self, pos: Pos) -> String {
        format!("// nerva: {}:{}:{}\n", self.file, pos.line, pos.col)
    }

    fn function(&mut self, d: &FnDecl) -> G<String> {
        let params_sig = d.params.iter().map(|p| format!("v_{}: Value", p.name)).collect::<Vec<_>>().join(", ");
        if let Some(fo) = &d.foreign {
            // a C function: the runtime looks the symbol up and calls it (RFC-003)
            let lib = fo.lib.as_ref().map_or("None".to_string(), |l| format!("Some({l:?})"));
            let ret = d.ret.as_ref().map_or("None".to_string(), |t| format!("Some({:?})", t.name));
            let pass = d.params.iter().map(|p| format!("v_{}", p.name)).collect::<Vec<_>>().join(", ");
            return Ok(format!("{}fn {}({params_sig}) -> R {{\n    nerva_runtime::ffi::call_foreign({:?}, {lib}, {ret}, vec![{pass}])\n}}\n\n", self.mark(d.pos), mangle(&d.name), d.name.rsplit('.').next().unwrap_or(&d.name)));
        }
        self.locals = d.params.iter().map(|p| p.name.clone()).collect();
        let params = d.params.iter().map(|p| format!("v_{}: Value", p.name)).collect::<Vec<_>>().join(", ");
        if self.int_fns.contains(&d.name) {
            let iparams = d.params.iter().map(|p| format!("v_{}: i64", p.name)).collect::<Vec<_>>().join(", ");
            let body = self.int_block(&d.body);
            let pass = d.params.iter().map(|p| format!("core::int_of(&v_{})?", p.name)).collect::<Vec<_>>().join(", ");
            return Ok(format!(
                "{}fn {}({iparams}) -> Result<i64, RtError> {{\n    Ok({body})\n}}\n\nfn {}({params}) -> R {{\n    Ok(Value::Int({}({pass})?))\n}}\n\n",
                self.mark(d.pos),
                imangle(&d.name),
                mangle(&d.name),
                imangle(&d.name)
            ));
        }
        // first in tail form; when no tail call to a user function came out of it, the plain form is smaller and faster
        (self.tail_mode, self.emitted_tail) = (true, false);
        let tail_body = self.block_tail(&d.body);
        self.tail_mode = false;
        if tail_body.is_ok() && self.emitted_tail {
            let body = move_single_use(tail_body?, &d.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
            self.tail_capable.insert(d.name.clone());
            let unpack: String = d.params.iter().enumerate().map(|(i, p)| format!("    let mut v_{}: Value = __a[{i}].clone();\n", p.name)).collect();
            let pass = d.params.iter().map(|p| format!("v_{}", p.name)).collect::<Vec<_>>().join(", ");
            return Ok(format!(
                "{}fn {}(__a: Vec<Value>) -> Result<core::Step, RtError> {{\n{unpack}    Ok({body})\n}}\n\nfn {}({params}) -> R {{\n    core::trampoline({}, vec![{pass}])\n}}\n\n",
                self.mark(d.pos),
                tmangle(&d.name),
                mangle(&d.name),
                tmangle(&d.name)
            ));
        }
        self.locals = d.params.iter().map(|p| p.name.clone()).collect();
        let body = move_single_use(self.block(&d.body)?, &d.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
        Ok(format!("{}fn {}({params}) -> R {{\n    Ok({body})\n}}\n\n", self.mark(d.pos), mangle(&d.name)))
    }

    /// A block of an integer function as a Rust expression of type `i64` (validated by `int_candidates`).
    fn int_block(&mut self, b: &Block) -> String {
        let mut s = String::from("{\n");
        for st in &b.stmts {
            if let Stmt::Let { name, value, .. } = st {
                s += &format!("let v_{name}: i64 = {};\n", self.int_expr(value));
            }
        }
        s += &self.int_expr(b.tail.as_ref().expect("validated"));
        s + "\n}"
    }

    fn int_expr(&mut self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::Int { value } => format!("{value}i64"),
            ExprKind::Bool { value } => value.to_string(),
            ExprKind::Var { name } => format!("v_{name}"),
            ExprKind::Binary { op, left, right } => {
                let (l, r) = (self.int_expr(left), self.int_expr(right));
                match op {
                    BinOp::Add => format!("core::iadd({l}, {r})?"),
                    BinOp::Sub => format!("core::isub({l}, {r})?"),
                    BinOp::Mul => format!("core::imul({l}, {r})?"),
                    BinOp::Eq => format!("({l} == {r})"),
                    BinOp::Ne => format!("({l} != {r})"),
                    BinOp::Lt => format!("({l} < {r})"),
                    BinOp::Gt => format!("({l} > {r})"),
                    BinOp::Le => format!("({l} <= {r})"),
                    BinOp::Ge => format!("({l} >= {r})"),
                    BinOp::And => format!("({l} && {r})"),
                    _ => format!("({l} || {r})"),
                }
            }
            ExprKind::If { cond, then, els } => format!("(if {} {} else {})", self.int_expr(cond), self.int_block(then), self.int_block(els)),
            ExprKind::Call { callee, args, .. } => {
                self.need(callee);
                format!("{}({})?", imangle(callee), args.iter().map(|a| self.int_expr(a)).collect::<Vec<_>>().join(", "))
            }
            _ => unreachable!("validated by int_candidates"),
        }
    }

    /// A block as a Rust block expression whose value is the tail (or `Unit`).
    fn block(&mut self, b: &Block) -> G<String> {
        let depth = self.locals.len();
        let mut s = String::from("{\n");
        for st in &b.stmts {
            s += &self.mark(stmt_pos(st));
            s += &self.stmt(st)?;
        }
        match &b.tail {
            Some(t) => {
                s += &self.mark(t.pos);
                s += &self.expr(t)?
            }
            None => s += "Value::Unit",
        }
        s += "\n}";
        self.locals.truncate(depth);
        Ok(s)
    }

    /// A block in tail form: a Rust block expression whose value is a `core::Step`.
    fn block_tail(&mut self, b: &Block) -> G<String> {
        let depth = self.locals.len();
        let mut s = String::from("{\n");
        for st in &b.stmts {
            s += &self.mark(stmt_pos(st));
            s += &self.stmt(st)?;
        }
        match &b.tail {
            Some(t) => {
                s += &self.mark(t.pos);
                s += &self.expr_tail(t)?
            }
            None => s += "core::Step::Done(Value::Unit)",
        }
        s += "\n}";
        self.locals.truncate(depth);
        Ok(s)
    }

    /// An expression in tail position, as a `core::Step`: a call to a user function becomes `Step::Tail`.
    fn expr_tail(&mut self, e: &Expr) -> G<String> {
        match &e.kind {
            ExprKind::If { cond, then, els } => Ok(format!("(if core::is_true(&{}) {} else {})", self.expr(cond)?, self.block_tail(then)?, self.block_tail(els)?)),
            ExprKind::Block { body } => self.block_tail(body),
            ExprKind::Match { scrutinee, arms } => self.matching(scrutinee, arms, true),
            ExprKind::Call { callee, args, .. } => {
                let target = self.resolve(callee).filter(|r| self.fns.contains_key(r)).unwrap_or_else(|| callee.clone());
                let plain = nerva_parser::type_arg_index(callee).is_none() && nerva_parser::fn_arg_index(callee).is_none();
                if plain && self.fns.get(&target) == Some(&args.len()) && !self.fns.contains_key("") {
                    self.need(&target);
                    self.tail_targets.insert(target.clone());
                    self.emitted_tail = true;
                    return Ok(format!("core::Step::Tail({}, vec![{}])", tmangle(&target), self.args(args)?.join(", ")));
                }
                Ok(format!("core::Step::Done({})", self.expr(e)?))
            }
            _ => Ok(format!("core::Step::Done({})", self.expr(e)?)),
        }
    }

    fn stmt(&mut self, s: &Stmt) -> G<String> {
        Ok(match s {
            Stmt::Let { name, ty: _, value, .. } => {
                let v = self.expr(value)?;
                self.locals.push(name.clone());
                format!("let mut v_{name}: Value = {v};\n")
            }
            Stmt::Expr { expr } => format!("let _ = {};\n", self.expr(expr)?),
            Stmt::Assign { pos, target, value } => match &target.kind {
                ExprKind::Var { name } if !name.contains('.') && self.locals.contains(name) => format!("v_{name} = {};\n", self.expr(value)?),
                ExprKind::Var { name } if name.contains('.') => {
                    let (recv, field) = name.rsplit_once('.').unwrap_or((name, ""));
                    let head = recv.split('.').next().unwrap_or(recv);
                    if !self.locals.iter().any(|l| l == head) {
                        return Err(self.no(*pos, "an assignment to a field"));
                    }
                    let mut r = format!("v_{head}.clone()");
                    for f in recv.split('.').skip(1) {
                        r = format!("core::field({r}, {f:?})?");
                    }
                    format!("core::assign({r}, {field:?}, {})?;\n", self.expr(value)?)
                }
                ExprKind::Field { operand, name, .. } => format!("core::assign({}, {name:?}, {})?;\n", self.expr(operand)?, self.expr(value)?),
                _ => return Err(self.no(*pos, "an assignment to a field")),
            },
            Stmt::For { var, iter, body, .. } => {
                self.n += 1;
                let (it, x) = (format!("__it{}", self.n), format!("__x{}", self.n));
                let iter = self.expr(iter)?;
                self.locals.push(var.clone());
                let b = self.block(body);
                self.locals.pop();
                format!("let {it} = {iter};\nif let Value::List(__xs) = &{it} {{\n    for {x} in __xs.iter() {{\n        let mut v_{var}: Value = {x}.clone();\n        let _ = {};\n    }}\n}}\n", b?)
            }
            Stmt::Continue { .. } => "continue;\n".into(),
            Stmt::Break { .. } => "break;\n".into(),
            Stmt::Return { value, .. } => match value {
                Some(v) if self.tail_mode => format!("return Ok(core::Step::Done({}));\n", self.expr(v)?),
                Some(v) => format!("return Ok({});\n", self.expr(v)?),
                None if self.tail_mode => "return Ok(core::Step::Done(Value::Unit));\n".into(),
                None => "return Ok(Value::Unit);\n".into(),
            },
            Stmt::Assert { expr, .. } => format!("if !core::is_true(&{}) {{\n    return Err(RtError::new(ErrorKind::Internal, \"assertion failed\".into()));\n}}\n", self.expr(expr)?),
            // only a test has these (the checker refuses `bind` and `teardown` elsewhere, and `lower` rewrites `when`), and a built program has no tests
            Stmt::Defer { pos, .. } => return Err(self.no(*pos, "`teardown`")),
            Stmt::Bind { pos, .. } => return Err(self.no(*pos, "`bind`")),
            Stmt::When { pos, .. } => return Err(self.no(*pos, "`when`")),
        })
    }

    fn args(&mut self, args: &[Expr]) -> G<Vec<String>> {
        args.iter().map(|a| self.expr(a)).collect()
    }

    /// A user function named by a `Var` (`Main.square`), for a list function's `f:`.
    fn fn_ref(&mut self, e: &Expr) -> G<String> {
        match &e.kind {
            ExprKind::Var { name } if self.fns.contains_key(name) => {
                self.need(name);
                Ok(mangle(name))
            }
            _ => Err(self.no(e.pos, "a function argument that is not a plain function name")),
        }
    }

    fn expr(&mut self, e: &Expr) -> G<String> {
        Ok(match &e.kind {
            ExprKind::Unit => "Value::Unit".into(),
            ExprKind::Int { value } => format!("Value::Int({value}i64)"),
            ExprKind::Str { value } => format!("Value::Str({value:?}.to_string())"),
            ExprKind::Bool { value } => format!("Value::Bool({value})"),
            ExprKind::Var { name } => {
                let mut parts = name.split('.');
                let head = parts.next().unwrap_or("");
                if !name.contains('.') && !self.locals.iter().any(|l| l == head) {
                    if name == "None" {
                        return Ok("Value::NoneV".into());
                    }
                    if self.variants.contains(name) {
                        return Ok(format!("core::variant({name:?})"));
                    }
                }
                if !self.locals.iter().any(|l| l == head) {
                    return Err(self.no(e.pos, &format!("`{name}` (not a local)")));
                }
                let parts: Vec<&str> = parts.collect();
                if parts.is_empty() {
                    format!("v_{head}.clone()")
                } else {
                    // read through a reference: only the field is cloned, not the whole record
                    parts.iter().fold(format!("v_{head}"), |s, f| format!("core::fieldr(&{s}, {f:?})?"))
                }
            }
            ExprKind::List { items } => format!("Value::list(vec![{}])", self.args(items)?.join(", ")),
            ExprKind::Call { callee, args, .. } => self.call(e, callee, args)?,
            ExprKind::Update { base, fields, .. } => {
                let base = self.expr(base)?;
                let mut ch = vec![];
                for f in fields {
                    ch.push(format!("({:?}, {})", f.name, self.expr(&f.value)?));
                }
                format!("core::update({base}, vec![{}])?", ch.join(", "))
            }
            ExprKind::Binary { op: BinOp::And, left, right } => format!("Value::Bool(core::is_true(&{}) && core::is_true(&{}))", self.expr(left)?, self.expr(right)?),
            ExprKind::Binary { op: BinOp::Or, left, right } => format!("Value::Bool(core::is_true(&{}) || core::is_true(&{}))", self.expr(left)?, self.expr(right)?),
            ExprKind::Binary { op: BinOp::Coalesce, left, right } => format!("match {} {{ Value::SomeV(__x) => *__x, _ => {} }}", self.expr(left)?, self.expr(right)?),
            ExprKind::Binary { op, left, right } => {
                let op = match op {
                    BinOp::Add => "Add",
                    BinOp::Sub => "Sub",
                    BinOp::Mul => "Mul",
                    BinOp::Eq => "Eq",
                    BinOp::Ne => "Ne",
                    BinOp::Lt => "Lt",
                    BinOp::Gt => "Gt",
                    BinOp::Le => "Le",
                    _ => "Ge",
                };
                format!("binary(Op::{op}, {}, {})?", self.expr(left)?, self.expr(right)?)
            }
            ExprKind::If { cond, then, els } => format!("(if core::is_true(&{}) {} else {})", self.expr(cond)?, self.block(then)?, self.block(els)?),
            ExprKind::Not { operand } => format!("Value::Bool(!core::is_true(&{}))", self.expr(operand)?),
            ExprKind::Field { operand, name, .. } => match &operand.kind {
                ExprKind::Var { name: v } if !v.contains('.') && self.locals.contains(v) => format!("core::fieldr(&v_{v}, {name:?})?"),
                _ => format!("core::fieldr(&{}, {name:?})?", self.expr(operand)?),
            },
            ExprKind::Block { body } => self.block(body)?,
            ExprKind::Dec { value } => format!("core::dec({value:?})?"),
            ExprKind::Dict { items } => {
                let vals = self.args(items)?;
                format!("core::dict(vec![{}])?", vals.chunks(2).map(|kv| format!("({}, {})", kv[0], kv[1])).collect::<Vec<_>>().join(", "))
            }
            ExprKind::Match { scrutinee, arms } => self.matching(scrutinee, arms, false)?,
            ExprKind::Try { operand } => {
                let early = if self.tail_mode { "core::Step::Done(Value::ErrV(__p))" } else { "Value::ErrV(__p)" };
                format!(
                    "match {} {{ Value::OkV(__v) => *__v, Value::ErrV(__p) => return Ok({early}), _ => return Err(RtError::new(ErrorKind::Internal, \"`?` on a non-Result\".into())) }}",
                    self.expr(operand)?
                )
            }
            ExprKind::Neg { operand } => format!("core::neg({})?", self.expr(operand)?),
            ExprKind::MethodCall { recv, name, args, .. } => {
                let r = self.expr(recv)?;
                self.method(e, r, name, args)?
            }
            ExprKind::Spawn { callee, args, .. } => {
                let callee = self.resolve(callee).filter(|r| self.fns.contains_key(r)).unwrap_or_else(|| callee.clone());
                if self.fns.get(&callee) != Some(&args.len()) {
                    return Err(self.no(e.pos, &format!("`spawn {callee}` with {} arguments", args.len())));
                }
                self.need(&callee);
                let vals = self.args(args)?;
                let lets: String = vals.iter().enumerate().map(|(i, v)| format!("let __a{i} = {v};\n")).collect();
                let pass: Vec<String> = (0..vals.len()).map(|i| format!("__a{i}")).collect();
                format!("{{\n{lets}task::spawn(move || {}({}))?\n}}", mangle(&callee), pass.join(", "))
            }
            ExprKind::Scope { body } => format!("{{\nlet __s = task::Scope::open();\nlet __b = {};\n__s.finish(__b)?\n}}", self.block(body)?),
            ExprKind::With { mode, lock, body } => {
                let m = match mode {
                    LockMode::Exclusive => 0,
                    LockMode::Read => 1,
                    LockMode::Write => 2,
                };
                format!("{{\nlet __l = {};\nlet __g = task::hold(&__l, {m})?;\n{}\n}}", self.expr(lock)?, self.block(body)?)
            }
        })
    }

    /// A Rust condition (over `place: &Value`) and the bindings a pattern makes: `(name, place)`.
    fn pattern(&self, p: &Pat, place: &str, conds: &mut Vec<String>, binds: &mut Vec<(String, String)>) -> G<()> {
        match p {
            Pat::Wild => {}
            Pat::Var { name, .. } => binds.push((name.clone(), place.to_string())),
            Pat::Bool { value } => conds.push(format!("*{place} == Value::Bool({value})")),
            Pat::Int { value } => conds.push(format!("*{place} == Value::Int({value}i64)")),
            Pat::Str { value } => conds.push(format!("*{place} == Value::Str({value:?}.to_string())")),
            Pat::Tuple { .. } => {}
            Pat::Ctor { name, binding, .. } => {
                match name.as_str() {
                    "Some" => conds.push(format!("matches!({place}, Value::SomeV(_))")),
                    "Ok" => conds.push(format!("matches!({place}, Value::OkV(_))")),
                    "Err" => conds.push(format!("matches!({place}, Value::ErrV(_))")),
                    "None" => conds.push(format!("matches!({place}, Value::NoneV)")),
                    n if self.variants.contains(n) => conds.push(format!("core::is_variant({place}, {n:?})")),
                    n => return Err(Unsupported(format!("the pattern `{n}`"))),
                }
                match binding.as_deref() {
                    Some(Pat::Tuple { items }) => {
                        for (i, item) in items.iter().enumerate() {
                            self.pattern(item, &format!("core::nth({place}, {i})"), conds, binds)?;
                        }
                    }
                    Some(b) => self.pattern(b, &format!("core::inner({place})"), conds, binds)?,
                    None => {}
                }
            }
        }
        Ok(())
    }

    fn matching(&mut self, scrutinee: &Expr, arms: &[Arm], tail: bool) -> G<String> {
        self.n += 1;
        let (m, label) = (format!("__m{}", self.n), format!("'arm{}", self.n));
        let mut s = format!("{{
let {m}: Value = {};
{label}: {{
", self.expr(scrutinee)?);
        for arm in arms {
            let (mut conds, mut binds) = (vec![], vec![]);
            self.pattern(&arm.pat, &format!("&{m}"), &mut conds, &mut binds).map_err(|u| self.no(arm.pos, &u.0))?;
            let depth = self.locals.len();
            let mut lets = String::new();
            for (name, place) in &binds {
                lets += &format!("let mut v_{name}: Value = ({place}).clone();\n");
                self.locals.push(name.clone());
            }
            let body = if tail { self.expr_tail(&arm.body)? } else { self.expr(&arm.body)? };
            self.locals.truncate(depth);
            let cond = if conds.is_empty() { "true".to_string() } else { conds.join(" && ") };
            s += &format!("if {cond} {{\n{lets}break {label} {body};\n}}\n");
        }
        s += "return Err(core::no_match());\n}\n}";
        Ok(s)
    }

    fn call(&mut self, e: &Expr, callee: &str, args: &[Expr]) -> G<String> {
        // `Contract.op` runs the implementation the composition binds (or the std default)
        if let Some((recv, f)) = callee.rsplit_once('.').filter(|_| !self.fns.contains_key(callee)) {
            let head = recv.split('.').next().unwrap_or(recv);
            if self.locals.iter().any(|l| l == head) {
                let mut r = format!("v_{head}.clone()");
                for p in recv.split('.').skip(1) {
                    r = format!("core::field({r}, {p:?})?");
                }
                return self.method(e, r, f, args);
            }
            if let Some(target) = callee.split_once('.').and_then(|(c, f)| self.lookup(c, f)) {
                return self.call(e, &target, args);
            }
        }
        if self.classes.contains_key(callee) {
            let mut vals = self.args(args)?.into_iter();
            let saved = std::mem::take(&mut self.locals);
            let mut fields = vec![];
            for d in self.chain(callee) {
                let v = match &d.init {
                    Some(init) => self.expr(init),
                    None => vals.next().ok_or_else(|| self.no(e.pos, &format!("a `{callee}` with too few arguments"))),
                };
                match v {
                    Ok(v) => fields.push(format!("({:?}, {v})", d.name)),
                    Err(err) => {
                        self.locals = saved;
                        return Err(err);
                    }
                }
            }
            self.locals = saved;
            return Ok(format!("core::object({callee:?}, vec![{}])", fields.join(", ")));
        }
        let written = callee;
        let bound = self.resolve(callee).filter(|r| self.fns.contains_key(r));
        let callee = bound.as_deref().unwrap_or(callee);
        if let Some(arity) = self.fns.get(callee) {
            if *arity != args.len() {
                return Err(self.no(e.pos, &format!("a call of `{callee}` with {} arguments", args.len())));
            }
            self.need(callee);
            // `Json.decode(raw, Card)`: the type name is passed as text
            let mut vals = vec![];
            for (i, a) in args.iter().enumerate() {
                vals.push(match (&a.kind, nerva_parser::type_arg_index(written) == Some(i)) {
                    (ExprKind::Var { name }, true) if !self.locals.iter().any(|l| l == name) => format!("Value::Str({name:?}.to_string())"),
                    // a function name argument (`ListOps.sort_by(xs, Task.id_of)`, `RouteOps.get(.., handler: Items.get, ..)`) is called by name
                    (ExprKind::Var { name }, _) if nerva_parser::fn_arg_index(written) == Some(i) && self.fns.contains_key(name) && !self.locals.iter().any(|l| l == name) => {
                        self.need(name);
                        self.dyn_fns.insert(name.clone());
                        format!("Value::Str({name:?}.to_string())")
                    }
                    _ => self.expr(a)?,
                });
            }
            return Ok(format!("{}({})?", mangle(callee), vals.join(", ")));
        }
        if self.variants.contains(callee) && !args.is_empty() {
            return Ok(format!("core::variant_with({callee:?}, vec![{}])", self.args(args)?.join(", ")));
        }
        if self.aliases.contains(callee) && args.len() == 1 || callee == "raw" && args.len() == 1 {
            return self.expr(&args[0]);
        }
        if prims::FS.contains(&callee) || prims::BYTES_IO.contains(&callee) {
            let f = if prims::FS.contains(&callee) { "fs" } else { "bytes_io" };
            return Ok(format!("nerva_runtime::host::{f}({callee:?}, &[{}])?", self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>()));
        }
        if prims::WEBCLIENT.contains(&callee) {
            self.webclient = true;
            return Ok(format!("nerva_runtime::host::webclient({callee:?}, &[{}])?", self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>()));
        }
        if prims::HOST.contains(&callee) {
            return Ok(format!("nerva_runtime::host::{callee}(&[{}])?", self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>()));
        }
        if let Some(path) = prims::route(callee) {
            return Ok(format!("{path}({callee:?}, &[{}])?", self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>()));
        }
        if let Some(fields) = self.records.get(callee).cloned() {
            if fields.len() != args.len() {
                return Err(self.no(e.pos, &format!("a `{callee}` with {} fields", args.len())));
            }
            let vals = self.args(args)?;
            let pairs: Vec<String> = fields.iter().zip(vals).map(|(f, v)| format!("({f:?}, {v})")).collect();
            return Ok(format!("core::record({callee:?}, vec![{}])", pairs.join(", ")));
        }
        match (callee, args) {
            ("Some", [a]) => Ok(format!("Value::SomeV(Box::new({}))", self.expr(a)?)),
            ("Ok", [a]) => Ok(format!("Value::OkV(Box::new({}))", self.expr(a)?)),
            ("Err", [a]) => Ok(format!("Value::ErrV(Box::new({}))", self.expr(a)?)),
            ("print", [a]) => Ok(format!("core::print(&{})", self.expr(a)?)),
            ("map" | "filter" | "all" | "any", [xs, f]) => {
                let (xs, f) = (self.expr(xs)?, self.fn_ref(f)?);
                Ok(format!("core::{callee}(&{xs}, |__x| {f}(__x))?"))
            }
            ("http_serve" | "tcp_serve", [port, h, limit]) => {
                let (port, limit) = (self.expr(port)?, self.expr(limit)?);
                let name = match &h.kind {
                    ExprKind::Var { name } if self.fns.contains_key(name) => name.clone(),
                    _ => return Err(self.no(h.pos, "a server handler that is not a plain function name")),
                };
                let arity = self.fns[&name];
                let ok = if callee == "http_serve" { (3..=5).contains(&arity) } else { arity == 1 };
                if !ok {
                    return Err(self.no(h.pos, &format!("a `{callee}` handler with {arity} parameters")));
                }
                let f = self.fn_ref(h)?;
                let pass: Vec<String> = (0..arity).map(|i| format!("__a[{i}].clone()")).collect();
                let call = format!("&mut |__a: Vec<Value>| {f}({})", pass.join(", "));
                Ok(if callee == "http_serve" {
                    format!("nerva_runtime::net::http_serve(core::int(&{port})?, {arity}, core::int(&{limit})?, {call})?")
                } else {
                    format!("nerva_runtime::net::tcp_serve(core::int(&{port})?, core::int(&{limit})?, {call})?")
                })
            }
            ("std_to_json", [v]) if !self.fns.contains_key(callee) => {
                let mut vs: Vec<&String> = self.variants.iter().collect();
                vs.sort();
                let pat = if vs.is_empty() { "\"\"".to_string() } else { vs.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(" | ") };
                Ok(format!("Value::Str(nerva_runtime::jsonops::encode(&{}, &|__n| matches!(__n, {pat}))?)", self.expr(v)?))
            }
            (b, _) if prims::JSON.contains(&b) => {
                let vals = self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>();
                Ok(format!("nerva_runtime::jsonops::call({b:?}, &[{vals}]).expect(\"json built-in\")?"))
            }
            (b, _) if prims::HOF.contains(&b) && !self.fns.contains_key(callee) => {
                let vals = self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>();
                Ok(format!("nerva_runtime::hof::call({b:?}, &[{vals}], &mut |__f, __a| __dyn_call(__f, __a))?"))
            }
            ("std_index_of", [_, _]) if !self.fns.contains_key(callee) => Ok(format!("nerva_runtime::hof::index_of(&[{}])?", self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>())),
            ("std_router_handle", _) if !self.fns.contains_key(callee) => {
                self.json_decode = true;
                let vals = self.args(args)?.iter().map(|a| format!("{a}, ")).collect::<String>();
                Ok(format!("nerva_runtime::router::handle(__types(), &[{vals}], &__sig, &mut |__f, __a| __dyn_call(__f, __a))?"))
            }
            ("std_from_json" | "std_from_json_list", [raw, ty]) if !self.fns.contains_key(callee) => {
                self.json_decode = true;
                Ok(format!("{{ let (__r, __t) = ({}, {}); match (&__r, &__t) {{ (Value::Str(__r), Value::Str(__t)) => __types().from_json({callee:?}, __r, __t), _ => return Err(RtError::new(ErrorKind::Internal, \"{callee} needs text\".into())) }} }}", self.expr(raw)?, self.expr(ty)?))
            }
            ("fold", [xs, init, f]) => {
                let (xs, init, f) = (self.expr(xs)?, self.expr(init)?, self.fn_ref(f)?);
                Ok(format!("core::fold(&{xs}, {init}, |__a, __x| {f}(__a, __x))?"))
            }
            (b, _) if BUILTINS.contains(&b) || prims::PURE.contains(&b) => {
                let mut list = String::new();
                for a in self.args(args)? {
                    let _ = write!(list, "{a}, ");
                }
                Ok(format!("core::builtin({b:?}, &[{list}]).expect(\"builtin\")?"))
            }
            _ => Err(self.no(e.pos, &format!("a call to `{callee}`"))),
        }
    }
}

/// A parameter that is read exactly once, in a body with no loop or closure, is moved instead of cloned:
/// `acc + x` on a growing text no longer copies the text on every call.
fn move_single_use(body: String, params: &[String]) -> String {
    if body.contains("for ") || body.contains("while ") || body.contains("loop ") || body.contains('|') {
        return body;
    }
    let mut body = body;
    for p in params {
        let name = format!("v_{p}");
        let at = |i: usize| {
            let before = body[..i].chars().next_back();
            let after = body[i + name.len()..].chars().next();
            !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
        };
        let hits: Vec<usize> = body.match_indices(&name).map(|(i, _)| i).filter(|&i| at(i)).collect();
        if let [i] = hits[..] {
            if body[i + name.len()..].starts_with(".clone()") {
                body.replace_range(i + name.len()..i + name.len() + ".clone()".len(), "");
            }
        }
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(src: &str) -> Program {
        let (toks, _) = nerva_lexer::lex("main.nrv", src);
        let items = nerva_parser::parse("main.nrv", toks).unwrap();
        let mut files = vec![SourceFile { name: "main.nrv".into(), items, external: false }];
        let _ = resolve_names(&mut files);
        lower(&Program { files })
    }

    fn perf(name: &str) -> String {
        std::fs::read_to_string(format!("{}/../../../benchmark/perf/{name}/main.nrv", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn a_tiny_program_generates_known_rust() {
        let p = generate(&program("class Main {\n  fn twice(n: integer) -> integer { n + n }\n\n  fn main() needs Console { print(to_text(self.twice(21))) }\n}\n"), "/rt").unwrap();
        // a function over integers only is typed: plain `i64` code plus a `Value` wrapper
        assert!(p.main_rs.contains("fn i_Main_twice(v_n: i64) -> Result<i64, RtError> {\n    Ok({\ncore::iadd(v_n, v_n)?\n})\n}"), "{}", p.main_rs);
        assert!(p.main_rs.contains("fn f_Main_twice(v_n: Value) -> R {\n    Ok(Value::Int(i_Main_twice(core::int_of(&v_n)?)?))\n}"), "{}", p.main_rs);
        let q = generate(&program("class Main {\n  fn twice(s: text) -> text { s + s }\n\n  fn main() needs Console { print(self.twice(\"a\")) }\n}\n"), "/rt").unwrap();
        assert!(q.main_rs.contains("fn f_Main_twice(v_s: Value) -> R {") && !q.main_rs.contains("fn i_"), "{}", q.main_rs);
        assert!(p.main_rs.contains("core::print(&core::builtin(\"to_text\", &[f_Main_twice(Value::Int(21i64))?, ]).expect(\"builtin\")?)"), "{}", p.main_rs);
        assert!(p.main_rs.contains("match f_Main_main()"));
        assert!(p.cargo_toml.contains("nerva-runtime = { path = \"/rt\" }"));
    }

    #[test]
    fn a_rust_line_maps_back_to_the_nerva_statement_above_it() {
        let p = generate(&program("class Main {\n  fn main() needs Console {\n    let a = 1\n    print(to_text(a))\n  }\n}\n"), "/rt").unwrap();
        let at = |needle: &str| p.main_rs.lines().position(|l| l.contains(needle)).unwrap() + 1;
        assert_eq!(locate(&p.main_rs, at("let mut v_a")).as_deref(), Some("main.nrv:3:9"));
        assert_eq!(locate(&p.main_rs, at("core::print")).as_deref(), Some("main.nrv:4:5"));
        assert_eq!(locate("no markers\n", 1), None);
    }

    #[test]
    fn every_perf_program_is_in_the_subset() {
        for n in ["fib", "lists", "text", "records"] {
            generate(&program(&perf(n)), "/rt").unwrap_or_else(|e| panic!("{n}: {e}"));
        }
    }

    #[test]
    fn a_program_without_an_entry_is_unsupported() {
        let e = generate(&program("class Main {\n  fn helper() -> integer { return 1 }\n}\n"), "/rt").err().expect("no main");
        assert!(e.0.contains("no `main`"), "{e}");
    }
}
