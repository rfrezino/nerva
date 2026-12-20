use super::*;

/// Standard modules whose contracts are pure and ambient (RFC-043); the older `std.http` and `std.config` still need a `needs`.
/// Std modules that are about an edge, not about rules: a `domain` or `usecase` file does not import them (E0633). A usecase that
/// needs one asks a domain contract that an `infra` (formats, config, client) or the `host` (delivery) implements.
const EDGE_STD: [(&str, &str); 11] = [("std.json", "a data format"), ("std.jsonlines", "a data format"), ("std.csv", "a data format"), ("std.url", "a data format"), ("std.encoding", "a data format"), ("std.regex", "pattern matching on raw input"), ("std.hash", "cryptographic primitives"), ("std.config", "configuration sources"), ("std.webclient", "an outside service"), ("std.http", "HTTP delivery"), ("std.route", "HTTP delivery")];

const PURE_STD: [&str; 22] = ["std.bytes", "std.route", "std.option", "std.result", "std.jsonlines", "std.error", "std.regex", "std.char", "std.duration", "std.hash", "std.map", "std.set", "std.json", "std.datetime", "std.url", "std.encoding", "std.list", "std.text", "std.num", "std.path", "std.fmt", "std.csv"];

impl Ck {
    pub(super) fn set_file(&mut self, f: &SourceFile) {
        self.file = f.name.clone();
        self.module = module_of(&f.name);
        self.external = f.external;
        self.imports = f.items.iter().filter_map(|i| if let Item::Import(im) = i { Some(im.path.clone()) } else { None }).collect();
    }

    /// A name defined in another module is usable only through an explicit `import`.
    pub(super) fn visible(&mut self, name: &str, def_module: &str, pos: Pos) {
        if !def_module.is_empty() && def_module != self.module && !self.imports.iter().any(|i| i == def_module) {
            let msg = format!("`{name}` is defined in module `{def_module}`, which is not imported");
            self.push(self.d("E0101", pos, msg).symbol(name).fix(format!("add `import {def_module}`")));
        }
    }

    pub(super) fn check_imports(&mut self, p: &Program) {
        let modules: Vec<String> = p.files.iter().map(|f| module_of(&f.name)).collect();
        let own: std::collections::HashSet<&String> = p.files.iter().zip(&modules).filter(|(f, _)| !f.external).map(|(_, m)| m).collect();
        for f in &p.files {
            self.file = f.name.clone();
            let me = module_of(&f.name);
            for item in &f.items {
                let Item::Import(im) = item else { continue };
                if !modules.contains(&im.path) {
                    self.push(self.d("E0101", im.pos, format!("unknown module `{}`", im.path)).symbol(&im.path));
                    continue;
                }
                // an own file's import of an own module is spelled exactly as the path: `nerva check` rewrites it when the module moves
                if !f.external && im.from.is_none() && own.contains(&im.path) {
                    let site = self.site(im.pos, im.path.chars().count() as u32, "import");
                    self.refs.add(format!("module:{}", im.path), site);
                }
                if let (false, Some(l), Some((_, what))) = (f.external, layer_of(&me).filter(|l| matches!(*l, "domain" | "usecase")), EDGE_STD.iter().find(|(m, _)| *m == im.path)) {
                    let msg = format!("{l} module `{me}` imports `{}` ({what}): rules and orchestration do not know the edge", im.path);
                    self.push(self.d("E0633", im.pos, msg).symbol(&im.path).fix("return domain values and let the `host` (delivery) or an `infra` (formats, config, services) do it; a usecase reaches it through a domain contract"));
                }
                if let (Some(from), Some(to)) = (layer_of(&me), layer_of(&im.path)) {
                    if rank(to) > rank(from) {
                        let msg = format!("{from} module `{me}` cannot depend on {to} module `{}`", im.path);
                        let fix = "declare a contract in the inner layer and bind the implementation in the composition root";
                        self.push(self.d("E0501", im.pos, msg).symbol(&im.path).fix(fix));
                    }
                }
            }
        }
    }

    /// E0606: raw environment access belongs in a host, the composition root, tests and unlayered files, never in another layer.
    pub(super) fn raw_env(&mut self, what: &str, pos: Pos) {
        let in_host = self.in_fn.split('.').next().is_some_and(|c| matches!(self.kinds.get(c), Some(DeclKind::Host)));
        if self.external || in_host || !layer_of(&self.module).is_some_and(|l| LAYERS.contains(&l)) {
            return;
        }
        let msg = format!("`{what}` reads the environment or the process arguments inside a layer; configuration is read through a config contract");
        self.push(self.d("E0606", pos, msg).symbol(what).fix("declare a config contract and read it from the composition root"));
    }

    pub(super) fn d(&self, code: &str, pos: Pos, msg: impl Into<String>) -> Diagnostic {
        Diagnostic::error(code, &self.file, pos.line, pos.col, msg)
    }

    pub(super) fn push(&mut self, d: Diagnostic) {
        self.diags.push(d);
    }

    pub(super) fn resolve(&mut self, t: &TypeRef) -> Ty {
        let want = |n: usize, s: &mut Self| {
            if t.args.len() != n && !s.rejected.contains(&t.name) {
                s.push(s.d("E0102", t.pos, format!("`{}` takes {n} type argument(s)", t.name)));
            }
        };
        match t.name.as_str() {
            "integer" => Ty::Int,
            "decimal" => Ty::Dec,
            "text" => Ty::Text,
            "bool" => Ty::Bool,
            "unit" => Ty::Unit,
            "Any" if self.module.starts_with("std.") => Ty::Any, // the type-directed std operations (`Json.encode`)
            "Secret" => Ty::Secret,
            "Mutex" => {
                want(0, self);
                Ty::Mutex
            }
            "RwLock" => {
                want(0, self);
                Ty::RwLock
            }
            "Map" => {
                want(2, self);
                Ty::Map(Box::new(t.args.first().map_or(Ty::Any, |a| self.resolve(a))), Box::new(t.args.get(1).map_or(Ty::Any, |a| self.resolve(a))))
            }
            "bytes" => {
                want(0, self);
                Ty::Bytes
            }
            "Set" => {
                want(1, self);
                Ty::Set(Box::new(t.args.first().map_or(Ty::Any, |a| self.resolve(a))))
            }
            "Handle" => {
                want(1, self);
                Ty::Task(Box::new(t.args.first().map_or(Ty::Any, |a| self.resolve(a))))
            }
            "List" => {
                want(1, self);
                Ty::List(Box::new(t.args.first().map_or(Ty::Any, |a| self.resolve(a))))
            }
            "Option" => {
                want(1, self);
                Ty::Opt(Box::new(t.args.first().map_or(Ty::Any, |a| self.resolve(a))))
            }
            "Result" => {
                want(2, self);
                let a = t.args.first().map_or(Ty::Any, |a| self.resolve(a));
                let b = t.args.get(1).map_or(Ty::Any, |a| self.resolve(a));
                Ty::Res(Box::new(a), Box::new(b))
            }
            n if self.tparams.iter().any(|p| p == n) => {
                want(0, self);
                Ty::Param(n.into())
            }
            n if self.types.contains_key(n) || self.records.contains_key(n) || self.enums.contains_key(n) => {
                let m = self.type_module[n].clone();
                self.visible(n, &m, t.pos);
                self.use_type(n, t.pos, "type");
                if let Some(params) = self.generics.get(n).cloned() {
                    if t.args.len() != params.len() {
                        let msg = format!("`{n}` takes {} type argument{}, found {}", params.len(), if params.len() == 1 { "" } else { "s" }, t.args.len());
                        self.push(self.d("E0102", t.pos, msg).symbol(n).fix(format!("write `{n}<{}>`", params.join(", "))));
                        return Ty::Any;
                    }
                    return Ty::Generic(n.into(), t.args.iter().map(|a| self.resolve(a)).collect());
                }
                Ty::Named(n.into())
            }
            n => {
                self.push(self.d("E0102", t.pos, format!("unknown type `{n}`")).symbol(n));
                Ty::Any
            }
        }
    }

    pub(super) fn lookup(&self, n: &str) -> Option<Ty> {
        self.scopes.iter().rev().find_map(|s| s.get(n).cloned())
    }

    pub(super) fn bind(&mut self, n: &str, t: Ty) {
        let s = self.scopes.last_mut().unwrap();
        s.remove(&format!("\0mut:{n}"));
        s.insert(n.into(), t);
    }

    /// The name just bound is a `var`: a marker key in the same scope (a `let` that shadows it removes the marker).
    pub(super) fn mark_mut(&mut self, n: &str) {
        self.scopes.last_mut().unwrap().insert(format!("\0mut:{n}"), Ty::Unit);
    }

    /// Is the innermost local called `n` a `var`?
    pub(super) fn is_mut(&self, n: &str) -> bool {
        self.scopes.iter().rev().find(|s| s.contains_key(n)).is_some_and(|s| s.contains_key(&format!("\0mut:{n}")))
    }

    pub(super) fn want(&mut self, got: &Ty, exp: &Ty, pos: Pos) -> bool {
        let ok = compat(got, exp);
        if !ok {
            let mut d = self.d("E0201", pos, format!("expected {exp}, found {got}"));
            match got {
                Ty::Opt(x) if compat(x, exp) => {
                    d = d.fix("unwrap the Option with `match`: `match <value> { Some(v) => ..., None => ... }`");
                }
                Ty::Bool if matches!(exp, Ty::Text | Ty::Int) => {
                    d = d.fix("there is no bool-to-text builtin; to get text from a bool use `if b { \"true\" } else { \"false\" }`");
                }
                _ => {}
            }
            self.push(d);
        }
        ok
    }

    /// What a test can `bind` `cap` to right now: the implementations of the contract in this program plus the toolchain's doubles for it.
    pub(super) fn bindable(&self, cap: &str) -> String {
        // read from the program being checked, so it lists what exists now; one in a module this file does not import says so
        let mut names: Vec<String> = self
            .impls
            .iter()
            .filter(|(_, ii)| ii.contracts.iter().any(|c| c == cap))
            .map(|(n, ii)| {
                if ii.module.is_empty() || ii.module == self.module || self.imports.iter().any(|i| *i == ii.module) { n.clone() } else { format!("{n} (needs `import {}`)", ii.module) }
            })
            .collect();
        names.sort();
        let mut doubles: Vec<&str> = crate::ty::DOUBLES
            .into_iter()
            .filter(|p| crate::ty::provider(p).is_some_and(|(c, _)| c == cap))
            .collect();
        doubles.sort();
        names.extend(doubles.into_iter().map(String::from));
        if names.is_empty() { String::new() } else { format!(" (can bind to: {})", names.join(", ")) }
    }

    pub(super) fn need(&mut self, cap: &str, callee: &str, pos: Pos) {
        // a pure standard contract (no operation has a `needs`) is ambient: `Json.decode` needs no declaration (RFC-043)
        if self.contracts.get(cap).is_some_and(|c| PURE_STD.contains(&c.module.as_str()) && c.ops.values().all(|s| s.needs.is_empty())) {
            return;
        }
        match self.ctx.clone() {
            Ctx::Fn { name, needs, .. } if !needs.iter().any(|n| n == cap) => {
                let msg = format!("`{callee}` needs {cap}, but fn `{name}` does not declare it");
                self.push(self.d("E0301", pos, msg).symbol(callee).fix(format!("add `needs {cap}` to fn {name} and to every caller up to main, then `bind` it in each test that reaches it")));
            }
            // the prelude's contracts have a default implementation, so a test needs no `bind`
            Ctx::Test { bound, .. } if !bound.iter().any(|b| b == cap) && !self.contracts.get(cap).is_some_and(|c| c.module.starts_with("std.")) => {
                let msg = format!("`{callee}` needs {cap}, which is not bound in this test");
                self.push(self.d("E0401", pos, msg).symbol(callee).fix(format!("add `bind {cap} to <provider>(...)` before this call{}", self.bindable(cap))));
            }
            _ => {}
        }
    }
}
