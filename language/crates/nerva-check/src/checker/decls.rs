use super::*;

impl Ck {
    pub(super) fn declare(&mut self, p: &Program) {
        let reserved = ["integer", "decimal", "text", "bool", "unit", "Secret", "Option", "List", "Result", "Map", "Set", "bytes", "Mutex", "RwLock", "Handle", "Some", "None", "Ok", "Err"];
        // types first (fns refer to them)
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                if let Item::Type(t) = item {
                    let Some(alias) = t.alias() else {
                        self.declare_enum(t, &reserved);
                        continue;
                    };
                    let inner = match alias.name.as_str() {
                        "integer" => Ty::Int,
                        "decimal" => Ty::Dec,
                        "text" => Ty::Text,
                        "bool" => Ty::Bool,
                        _ => {
                            self.push(self.d("E0102", alias.pos, "a domain type must wrap integer, decimal, text or bool"));
                            Ty::Any
                        }
                    };
                    if reserved.contains(&t.name.as_str()) || self.types.contains_key(&t.name) || self.enums.contains_key(&t.name) {
                        self.redefined(t.pos, &t.name, &reserved);
                    } else {
                        self.types.insert(t.name.clone(), inner);
                        self.type_module.insert(t.name.clone(), self.module.clone());
                        self.decl(format!("type:{}", t.name), "newtype", t.pos, &t.name, false);
                    }
                }
            }
        }
        self.declare_records(p, &reserved);
        self.declare_contracts(p, &reserved);
        let mut tests = vec![];
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                match item {
                    Item::Fn(d) => {
                        self.in_fn = d.name.clone();
                        self.tparams = d.type_params.clone();
                        let params: Vec<Ty> = d.params.iter().enumerate().map(|(i, x)| self.param_ty(i, x)).collect();
                        for (x, t) in d.params.iter().zip(&params) {
                            self.recommend(&x.name, x.pos, t);
                        }
                        let ret = d.ret.as_ref().map_or(Ty::Unit, |r| self.resolve(r));
                        self.tparams.clear();
                        for n in &d.needs {
                            self.check_need(n);
                        }
                        let needs = d.needs.iter().map(|n| n.name.clone()).collect();
                        let dup = self.fns.contains_key(&d.name) || builtin(&d.name).is_some() || reserved.contains(&d.name.as_str());
                        if dup || self.types.contains_key(&d.name) || self.enums.contains_key(&d.name) || self.variants.contains_key(&d.name) {
                            self.redefined(d.pos, &d.name, &reserved);
                        } else {
                            if d.params.first().is_some_and(|p| p.name == "self") {
                                self.fn_instance.insert(d.name.clone());
                            }
                            self.fn_params.insert(d.name.clone(), d.params.iter().map(|p| p.name.clone()).collect());
                            self.fns.insert(d.name.clone(), Sig { params, ret, needs, module: self.module.clone(), visibility: d.visibility, class: d.name.split('.').next().unwrap_or_default().to_string() });
                            let bare = d.name.rsplit('.').next().unwrap_or(&d.name);
                            self.decl(format!("fn:{}", d.name), "function", d.pos, bare, d.foreign.is_some());
                            if let (Some(cp), Some((class, _))) = (d.class_pos, d.name.split_once('.')) {
                                self.decl(format!("class:{class}"), "class", cp, class, false);
                            }
                        }
                    }
                    Item::Application(a) => self.decl(format!("app:{}", a.name), "composition", a.pos, &a.name, false),
                    Item::Test(t) => {
                        if tests.contains(&t.name) {
                            self.push(self.d("E0103", t.pos, format!("test `{}` is already defined", t.name)));
                        }
                        tests.push(t.name.clone());
                    }
                    _ => {}
                }
            }
        }
        self.declare_impls(p, &reserved);
        self.declare_hierarchy(p);
    }

    pub(super) fn declare_records(&mut self, p: &Program, reserved: &[&str]) {
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                let Item::Record(r) = item else { continue };
                if reserved.contains(&r.name.as_str()) || self.types.contains_key(&r.name) || self.enums.contains_key(&r.name) || self.variants.contains_key(&r.name) || self.records.contains_key(&r.name) {
                    self.redefined(r.pos, &r.name, reserved);
                } else {
                    self.records.insert(r.name.clone(), vec![]);
                    if !r.type_params.is_empty() {
                        self.generics.insert(r.name.clone(), r.type_params.clone());
                    }
                    self.type_module.insert(r.name.clone(), self.module.clone());
                    if r.class.is_some() {
                        self.decl(format!("class:{}", r.name), "class", r.pos, &r.name, false);
                    } else {
                        self.decl(format!("record:{}", r.name), "record", r.pos, &r.name, false);
                    }
                }
            }
        }
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                let Item::Record(r) = item else { continue };
                if self.type_module.get(&r.name) != Some(&self.module) {
                    continue; // duplicate, already reported
                }
                let mut fields: Vec<(String, Ty)> = vec![];
                self.in_fn = r.name.clone();
                self.tparams = r.type_params.clone();
                for fd in &r.fields {
                    self.decl(format!("field:{}.{}", r.name, fd.name), "field", fd.pos, &fd.name, false);
                    let t = self.resolve(&fd.ty);
                    // a record's own `id` is already scoped by the record (`Task.id`); other fields and parameters still ask
                    if fd.name != "id" {
                        self.recommend(&fd.name, fd.pos, &t);
                    }
                    if fields.iter().any(|(n, _)| *n == fd.name) {
                        self.push(self.d("E0103", fd.pos, format!("field `{}` is already defined", fd.name)));
                    }
                    fields.push((fd.name.clone(), t));
                }
                if let Some(decls) = &r.class {
                    let info = decls.iter().zip(&fields).map(|(fd, (_, t))| FieldInfo { owner: r.name.clone(), name: fd.name.clone(), ty: t.clone(), visibility: fd.visibility, readonly: fd.readonly, init: fd.init.is_some() }).collect();
                    self.class_fields.insert(r.name.clone(), info);
                }
                self.records.insert(r.name.clone(), fields);
                self.tparams.clear();
            }
        }
    }

    pub(super) fn declare_contracts(&mut self, p: &Program, reserved: &[&str]) {
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                let Item::Contract(c) = item else { continue };
                if self.taken(&c.name, reserved) {
                    self.redefined(c.pos, &c.name, reserved);
                    continue;
                }
                if let Some(l) = layer_of(&self.module).filter(|l| !matches!(*l, "domain" | "usecase")) {
                    self.push(self.d("E0502", c.pos, format!("contracts belong in domain, not {l}")).symbol(&c.name).fix("move the contract to a file under `domain/` (`nerva check` moves a file that holds only domain declarations)"));
                }
                let mut ops = HashMap::new();
                self.in_fn = c.name.clone();
                self.decl(format!("contract:{}", c.name), "contract", c.pos, &c.name, false);
                for o in &c.ops {
                    self.decl(format!("op:{}.{}", c.name, o.name), "operation", o.pos, &o.name, false);
                    for n in &o.needs {
                        self.check_need(n);
                        if !CAPS.contains(&n.name.as_str()) && self.known_need(&n.name) {
                            let msg = format!("contract operation `{}.{}` needs `{}`, which is not a capability", c.name, o.name, n.name);
                            self.push(self.d("E0619", n.pos, msg).symbol(&n.name).fix("a contract operation declares capabilities (effects) only; the implementation's own contract dependencies stay its detail"));
                        }
                    }
                    let sig = self.op_sig(&o.params, &o.ret, o.needs.iter().map(|n| n.name.clone()).collect());
                    if ops.insert(o.name.clone(), sig).is_some() {
                        self.push(self.d("E0103", o.pos, format!("operation `{}` is already defined", o.name)));
                    }
                }
                self.contracts.insert(c.name.clone(), ContractInfo { module: self.module.clone(), ops });
            }
        }
    }

    pub(super) fn declare_impls(&mut self, p: &Program, reserved: &[&str]) {
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                let Item::Implementation(i) = item else { continue };
                if self.taken(&i.name, reserved) {
                    self.redefined(i.pos, &i.name, reserved);
                    continue;
                }
                let infra = matches!(self.kinds.get(&i.name), Some(DeclKind::Infra | DeclKind::Host)); // E0510 names a misplaced infra; E0513 a host that satisfies
                if let Some(l) = layer_of(&self.module).filter(|l| !infra && !["infra", "host"].contains(l)) {
                    self.push(self.d("E0502", i.pos, format!("implementations belong in infra or host, not {l}")).symbol(&i.name));
                }
                self.in_fn = i.name.clone();
                self.decl(format!("impl:{}", i.name), "implementation", i.pos, &i.name, false);
                let known = self.impl_contracts(i);
                let mut fns: HashMap<String, Sig> = HashMap::new();
                for f in &i.fns {
                    self.in_fn = format!("{}.{}", i.name, f.name);
                    for (cn, c) in known.iter().filter(|(_, c)| c.ops.contains_key(&f.name)) {
                        let _ = c;
                        let key = format!("op:{cn}.{}", f.name);
                        self.decl(key.clone(), "operation", f.pos, &f.name, false);
                        self.refs.impl_ops.entry(format!("{}.{}", i.name, f.name)).or_default().push(key);
                    }
                    for n in &f.needs {
                        self.check_need(n);
                    }
                    let needs = f.needs.iter().map(|n| n.name.clone()).collect();
                    let sig = self.op_sig(&f.params, &f.ret, needs);
                    if fns.insert(f.name.clone(), sig.clone()).is_some() {
                        self.push(self.d("E0103", f.pos, format!("`{}` is already defined", f.name)));
                    }
                    self.check_op(f, &sig, &known);
                }
                for (name, c) in &known {
                    let mut missing: Vec<&String> = c.ops.keys().filter(|o| !fns.contains_key(*o)).collect();
                    missing.sort();
                    for o in missing {
                        self.push(self.d("E0603", i.pos, format!("`{}` does not implement `{name}.{o}`", i.name)).symbol(&i.name));
                    }
                }
                let contracts = i.contracts.iter().map(|c| c.name.clone()).collect();
                self.impls.insert(i.name.clone(), ImplInfo { module: self.module.clone(), contracts, fns });
            }
        }
    }

    /// The contracts of an implementation that exist and are visible; unknown ones are E0102, repeats E0608.
    fn impl_contracts(&mut self, i: &ImplDecl) -> Vec<(String, ContractInfo)> {
        let mut known: Vec<(String, ContractInfo)> = vec![];
        let mut seen = std::collections::HashSet::new();
        for r in &i.contracts {
            if !seen.insert(r.name.clone()) {
                self.push(self.d("E0608", r.pos, format!("contract `{}` is listed twice in `{}`", r.name, i.name)).symbol(&r.name));
                continue;
            }
            match self.contracts.get(&r.name).cloned() {
                None => self.push(self.d("E0102", r.pos, format!("unknown contract `{}`", r.name)).symbol(&r.name)),
                Some(c) => {
                    self.visible(&r.name, &c.module, r.pos);
                    self.use_type(&r.name, r.pos, "satisfies");
                    known.push((r.name.clone(), c));
                }
            }
        }
        known
    }

    /// One function of an implementation: it must be an operation of at least one contract, and match the
    /// signature in each contract that has it.
    fn check_op(&mut self, f: &FnDecl, sig: &Sig, known: &[(String, ContractInfo)]) {
        let owners: Vec<&(String, ContractInfo)> = known.iter().filter(|(_, c)| c.ops.contains_key(&f.name)).collect();
        if !known.is_empty() && owners.is_empty() {
            let names = known.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join("` or `");
            self.push(self.d("E0603", f.pos, format!("`{}` is not an operation of `{names}`", f.name)).symbol(&f.name));
        }
        for (name, c) in owners {
            let op = &c.ops[&f.name];
            if op.params != sig.params || op.ret != sig.ret {
                self.push(self.d("E0603", f.pos, format!("`{}` does not match the signature in `{name}`", f.name)).symbol(&f.name));
            }
            // effects belong to the contract: an implementation of a `std` contract may use fewer capabilities, never more
            // shortcut: other contracts declare effects as an option and are not held to them, enforce them when contracts migrate
            for cap in sig.needs.iter().filter(|n| c.module.starts_with("std.") && CAPS.contains(&n.as_str()) && !op.needs.contains(n)) {
                let msg = format!("`{}` needs {cap}, but `{name}.{}` does not declare it", f.name, f.name);
                self.push(self.d("E0618", f.pos, msg).symbol(&f.name).fix(format!("add `needs {cap}` to `{name}.{}` so callers see the effect, or stop using {cap}", f.name)));
            }
        }
    }

    pub(super) fn op_sig(&mut self, params_decl: &[Param], ret: &Option<TypeRef>, needs: Vec<String>) -> Sig {
        let params: Vec<Ty> = params_decl.iter().enumerate().map(|(i, x)| self.param_ty(i, x)).collect();
        for (x, t) in params_decl.iter().zip(&params) {
            self.recommend(&x.name, x.pos, t);
        }
        let ret = ret.as_ref().map_or(Ty::Unit, |r| self.resolve(r));
        Sig { params, ret, needs, module: self.module.clone(), visibility: Visibility::Public, class: String::new() }
    }

    /// A parameter's type; `self` has no written type (`lower` named its class), so it records no reference.
    fn param_ty(&mut self, i: usize, x: &Param) -> Ty {
        if i == 0 && x.name == "self" {
            Ty::Named(x.ty.name.clone())
        } else {
            self.resolve(&x.ty)
        }
    }

    /// RFC-023: a primitive that looks like money or an identifier suggests a domain type.
    pub(super) fn recommend(&mut self, name: &str, pos: Pos, ty: &Ty) {
        if self.module.starts_with("std.") || !matches!(ty, Ty::Int | Ty::Dec | Ty::Text) {
            return;
        }
        let n = name.to_lowercase();
        // an integer `total` is usually a count, and `next_id` a counter, not an identifier of an entity
        let money = ["price", "amount", "total", "cost", "balance", "fee", "tax", "salary"].iter().any(|k| (n == *k || n.ends_with(&format!("_{k}"))) && !(*k == "total" && matches!(ty, Ty::Int)));
        let id = (n == "id" || n.ends_with("_id")) && !["next_id", "last_id", "max_id"].contains(&n.as_str());
        let advice = if money && matches!(ty, Ty::Int | Ty::Dec) { format!("a domain type such as `type Price = {ty}`: build one with `Price(x)`, unwrap it with `raw(price)`") } else if id { format!("a domain type such as `type CustomerId = {ty}`: build one with `CustomerId(x)`, unwrap it with `raw(id)`") } else { return };
        let msg = format!("`{name}` is {ty}; consider {advice}");
        self.push(Diagnostic::recommendation("R0701", &self.file, pos.line, pos.col, msg).symbol(name));
    }

    pub(super) fn known_need(&self, n: &str) -> bool {
        CAPS.contains(&n) || self.contracts.contains_key(n)
    }

    pub(super) fn check_need(&mut self, n: &Need) {
        if n.name == "Env" || n.name == "Args" {
            self.raw_env(&format!("needs {}", n.name), n.pos);
        }
        if !self.known_need(&n.name) {
            self.push(self.d("E0303", n.pos, format!("unknown capability or contract `{}`", n.name)).symbol(&n.name));
        } else if let Some(m) = self.contracts.get(&n.name).map(|c| c.module.clone()) {
            self.visible(&n.name, &m, n.pos);
            self.use_type(&n.name, n.pos, "needs");
        }
    }

    /// `type K = A | B`: the enum and its variants share the program-wide type namespace (E0103); a malformed one is E0206.
    fn declare_enum(&mut self, t: &TypeDecl, reserved: &[&str]) {
        let vs = t.variants();
        let mut seen: Vec<&str> = vec![];
        let mut bad = false;
        for v in vs {
            let why = if v.payload.len() > 1 {
                Some(format!("variant `{}` carries {} values; a variant carries at most one (use a record for more)", v.name, v.payload.len()))
            } else if !v.name.starts_with(|c: char| c.is_uppercase()) {
                Some(format!("variant `{}` must start with an uppercase letter", v.name))
            } else if seen.contains(&v.name.as_str()) {
                Some(format!("variant `{}` is listed twice", v.name))
            } else {
                None
            };
            if let Some(why) = why {
                bad = true;
                self.push(self.d("E0206", v.pos, format!("malformed enum `{}`: {why}", t.name)).fix("write `type Name = First | Second` with two or more distinct uppercase variant names"));
            }
            seen.push(&v.name);
        }
        if vs.len() < 2 && !bad {
            self.push(self.d("E0206", t.pos, format!("enum `{}` needs at least two variants", t.name)).fix("write `type Name = First | Second` with two or more distinct uppercase variant names"));
        }
        if reserved.contains(&t.name.as_str()) || self.types.contains_key(&t.name) || self.enums.contains_key(&t.name) {
            self.redefined(t.pos, &t.name, &reserved);
            return;
        }
        self.enums.insert(t.name.clone(), vec![]);
        self.type_module.insert(t.name.clone(), self.module.clone());
        self.decl(format!("type:{}", t.name), "enum", t.pos, &t.name, false);
        for v in vs {
            if !v.name.starts_with(|c: char| c.is_uppercase()) || v.payload.len() > 1 || self.enums[&t.name].contains(&v.name) {
                continue; // reported as E0206
            }
            if self.taken(&v.name, reserved) {
                self.redefined(v.pos, &v.name, reserved);
                continue;
            }
            self.enums.get_mut(&t.name).unwrap().push(v.name.clone());
            self.variants.insert(v.name.clone(), t.name.clone());
            if let Some(p) = v.payload.first() {
                self.variant_payload.insert(v.name.clone(), p.clone());
            }
            self.decl(format!("variant:{}", v.name), "variant", v.pos, &v.name, false);
        }
    }

    /// E0103 for a name that is a built-in (with a rename fix) or already defined.
    fn redefined(&mut self, pos: Pos, name: &str, reserved: &[&str]) {
        let d = if reserved.contains(&name) {
            self.rejected.insert(name.to_string());
            self.d("E0103", pos, format!("`{name}` is a built-in name and cannot be redefined")).fix(format!("rename it, for example `{name}Item`"))
        } else if CAPS.contains(&name) {
            self.d("E0103", pos, format!("`{name}` is a capability name (`needs {name}`) and cannot name a class, infra or host that satisfies a contract")).fix(format!("rename it, for example `{name}Item`"))
        } else {
            self.d("E0103", pos, format!("`{name}` is already defined"))
        };
        self.push(d.symbol(name));
    }

    pub(super) fn taken(&self, name: &str, reserved: &[&str]) -> bool {
        reserved.contains(&name)
            || self.types.contains_key(name)
            || self.enums.contains_key(name)
            || self.variants.contains_key(name)
            || self.fns.contains_key(name)
            || self.contracts.contains_key(name)
            || self.impls.contains_key(name)
            || CAPS.contains(&name)
    }
}
