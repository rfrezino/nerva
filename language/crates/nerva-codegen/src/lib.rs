//! Generates Rust from a checked, lowered Nerva program (RFC-014, spike). The dynamic `Value` is kept everywhere, so every
//! operation is a call into `nerva-runtime`, the code the interpreter runs too. Only a small subset is supported; anything
//! else is `Unsupported("<construct> at file:line:col")`, never wrong code.
//!
//! Shortcuts of the spike: no tail-call elimination (the program runs on a 1 GiB stack instead), no capabilities beyond
//! `print`, no classes with fields, enums, `match`, `?`, tasks or generics.
use nerva_parser::*;
use std::collections::HashMap;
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
const BUILTINS: &[&str] = &["to_text", "range", "length", "bit_and", "bit_or", "bit_xor", "shift_left", "shift_right", "div", "rem", "min", "max"];

/// `runtime_path` is the directory of the `nerva-runtime` crate the generated project depends on.
pub fn generate(p: &Program, runtime_path: &str) -> G<Project> {
    let mut g = Gen { file: String::new(), fns: HashMap::new(), records: HashMap::new(), locals: vec![], n: 0 };
    let mut out = String::new();
    for f in p.files.iter().filter(|f| !f.external) {
        for i in &f.items {
            match i {
                Item::Fn(d) => {
                    g.fns.insert(d.name.clone(), d.params.len());
                }
                Item::Record(r) if r.class.is_none() && r.type_params.is_empty() => {
                    g.records.insert(r.name.clone(), r.fields.iter().map(|x| x.name.clone()).collect());
                }
                Item::Record(r) => return Err(g.at(&f.name, r.pos, "a class with fields or a generic record")),
                Item::Import(_) | Item::Test(_) => {}
                Item::Type(t) => return Err(g.at(&f.name, t.pos, "an enum or newtype")),
                Item::Contract(c) => return Err(g.at(&f.name, c.pos, "a contract")),
                Item::Implementation(i) => return Err(g.at(&f.name, i.pos, "an implementation")),
                Item::Application(a) => return Err(g.at(&f.name, a.pos, "an application")),
                Item::Class(c) => return Err(g.at(&f.name, c.pos, "a class")),
                Item::TestFor(t) => return Err(g.at(&f.name, t.pos, "a test group")),
            }
        }
    }
    for f in p.files.iter().filter(|f| !f.external) {
        g.file = f.name.clone();
        for i in &f.items {
            if let Item::Fn(d) = i {
                out += &g.function(d)?;
            }
        }
    }
    let Some((_, entry)) = entry_candidates(p).into_iter().next() else { return Err(Unsupported("a program with no `main`".into())) };
    let main_rs = format!(
        "#![allow(unused, non_snake_case)]\nuse nerva_runtime::core;\nuse nerva_runtime::ops::{{binary, Op}};\nuse nerva_runtime::{{RtError, Value, R}};\n\n{out}\n\
         fn main() {{\n    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(|| match {}() {{\n        Ok(Value::ErrV(e)) => {{ eprintln!(\"main returned an error: {{e:?}}\"); 1 }}\n        Ok(_) => 0,\n        Err(e) => {{ eprintln!(\"runtime error[{{}}]: {{}}\", e.kind.as_str(), e.message); 1 }}\n    }}).unwrap().join().unwrap();\n    std::process::exit(code);\n}}\n",
        mangle(&entry.name)
    );
    let cargo_toml = format!(
        "[package]\nname = \"nerva-app\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[dependencies]\nnerva-runtime = {{ path = {runtime_path:?} }}\n\n[profile.release]\nopt-level = 3\ncodegen-units = 1\npanic = \"abort\"\n\n[workspace]\n"
    );
    Ok(Project { cargo_toml, main_rs })
}

fn mangle(name: &str) -> String {
    format!("f_{}", name.replace('.', "_"))
}

struct Gen {
    file: String,
    fns: HashMap<String, usize>,
    records: HashMap<String, Vec<String>>,
    locals: Vec<String>,
    n: usize,
}

impl Gen {
    fn at(&self, file: &str, pos: Pos, what: &str) -> Unsupported {
        Unsupported(format!("{what} at {file}:{}:{}", pos.line, pos.col))
    }

    fn no(&self, pos: Pos, what: &str) -> Unsupported {
        self.at(&self.file, pos, what)
    }

    fn function(&mut self, d: &FnDecl) -> G<String> {
        if d.foreign.is_some() || !d.type_params.is_empty() || d.params.iter().any(|p| p.name == "self") {
            return Err(self.no(d.pos, "a foreign, generic or `self` function"));
        }
        self.locals = d.params.iter().map(|p| p.name.clone()).collect();
        let params = d.params.iter().map(|p| format!("v_{}: Value", p.name)).collect::<Vec<_>>().join(", ");
        let body = self.block(&d.body)?;
        Ok(format!("fn {}({params}) -> R {{\n    Ok({body})\n}}\n\n", mangle(&d.name)))
    }

    /// A block as a Rust block expression whose value is the tail (or `Unit`).
    fn block(&mut self, b: &Block) -> G<String> {
        let depth = self.locals.len();
        let mut s = String::from("{\n");
        for st in &b.stmts {
            s += &self.stmt(st)?;
        }
        match &b.tail {
            Some(t) => s += &self.expr(t)?,
            None => s += "Value::Unit",
        }
        s += "\n}";
        self.locals.truncate(depth);
        Ok(s)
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
                Some(v) => format!("return Ok({});\n", self.expr(v)?),
                None => "return Ok(Value::Unit);\n".into(),
            },
            Stmt::Assert { pos, .. } => return Err(self.no(*pos, "`assert`")),
            Stmt::Defer { pos, .. } => return Err(self.no(*pos, "`teardown`")),
            Stmt::Bind { pos, .. } => return Err(self.no(*pos, "`bind`")),
            Stmt::When { pos, .. } => return Err(self.no(*pos, "`when`")),
        })
    }

    fn args(&mut self, args: &[Expr]) -> G<Vec<String>> {
        args.iter().map(|a| self.expr(a)).collect()
    }

    /// A user function named by a `Var` (`Main.square`), for a list function's `f:`.
    fn fn_ref(&self, e: &Expr) -> G<String> {
        match &e.kind {
            ExprKind::Var { name } if self.fns.contains_key(name) => Ok(mangle(name)),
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
                if !self.locals.iter().any(|l| l == head) {
                    return Err(self.no(e.pos, &format!("`{name}` (not a local)")));
                }
                let mut s = format!("v_{head}.clone()");
                for f in parts {
                    s = format!("core::field({s}, {f:?})?");
                }
                s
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
            ExprKind::Binary { op: BinOp::Coalesce, .. } => return Err(self.no(e.pos, "`??`")),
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
            ExprKind::Field { operand, name, .. } => format!("core::field({}, {name:?})?", self.expr(operand)?),
            ExprKind::Block { body } => self.block(body)?,
            ExprKind::Dec { .. } => return Err(self.no(e.pos, "a decimal literal")),
            ExprKind::Dict { .. } => return Err(self.no(e.pos, "a dictionary literal")),
            ExprKind::Match { .. } => return Err(self.no(e.pos, "`match`")),
            ExprKind::Try { .. } => return Err(self.no(e.pos, "`?`")),
            ExprKind::Neg { .. } => return Err(self.no(e.pos, "unary minus")),
            ExprKind::MethodCall { .. } => return Err(self.no(e.pos, "a method call on a value")),
            ExprKind::Spawn { .. } | ExprKind::Scope { .. } | ExprKind::With { .. } => return Err(self.no(e.pos, "a task, scope or lock")),
        })
    }

    fn call(&mut self, e: &Expr, callee: &str, args: &[Expr]) -> G<String> {
        if let Some(arity) = self.fns.get(callee) {
            if *arity != args.len() {
                return Err(self.no(e.pos, &format!("a call of `{callee}` with {} arguments", args.len())));
            }
            return Ok(format!("{}({})?", mangle(callee), self.args(args)?.join(", ")));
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
            ("print", [a]) => Ok(format!("core::print(&{})", self.expr(a)?)),
            ("map" | "filter" | "all" | "any", [xs, f]) => {
                let (xs, f) = (self.expr(xs)?, self.fn_ref(f)?);
                Ok(format!("core::{callee}(&{xs}, |__x| {f}(__x))?"))
            }
            ("fold", [xs, init, f]) => {
                let (xs, init, f) = (self.expr(xs)?, self.expr(init)?, self.fn_ref(f)?);
                Ok(format!("core::fold(&{xs}, {init}, |__a, __x| {f}(__a, __x))?"))
            }
            (b, _) if BUILTINS.contains(&b) => {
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
        assert!(p.main_rs.contains("fn f_Main_twice(v_n: Value) -> R {\n    Ok({\nbinary(Op::Add, v_n.clone(), v_n.clone())?\n})\n}"), "{}", p.main_rs);
        assert!(p.main_rs.contains("core::print(&core::builtin(\"to_text\", &[f_Main_twice(Value::Int(21i64))?, ]).expect(\"builtin\")?)"), "{}", p.main_rs);
        assert!(p.main_rs.contains("match f_Main_main()"));
        assert!(p.cargo_toml.contains("nerva-runtime = { path = \"/rt\" }"));
    }

    #[test]
    fn every_perf_program_is_in_the_subset() {
        for n in ["fib", "lists", "text", "records"] {
            generate(&program(&perf(n)), "/rt").unwrap_or_else(|e| panic!("{n}: {e}"));
        }
    }

    #[test]
    fn something_outside_the_subset_is_unsupported_with_a_position() {
        let src = "class Main {\n  fn main() needs Console { print(match 1 { 1 => \"a\", _ => \"b\" }) }\n}\n";
        let e = generate(&program(src), "/rt").err().expect("match is not supported");
        assert!(e.0.contains("`match` at main.nrv:2:"), "{e}");
    }
}
