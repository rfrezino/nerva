use super::*;

impl Ck {
    pub(super) fn declare(&mut self, p: &Program) {
        let reserved = ["integer", "decimal", "text", "bool", "unit", "Secret", "Option", "List", "Result", "Mutex", "RwLock", "Task", "Some", "None", "Ok", "Err"];
        // types first (fns refer to them)
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                if let Item::Type(t) = item {
                    let inner = match t.inner.name.as_str() {
                        "integer" => Ty::Int,
                        "decimal" => Ty::Dec,
                        "text" => Ty::Text,
                        "bool" => Ty::Bool,
                        _ => {
                            self.push(self.d("E0102", t.inner.pos, "a domain type must wrap integer, decimal, text or bool"));
                            Ty::Any
                        }
                    };
                    if reserved.contains(&t.name.as_str()) || self.types.contains_key(&t.name) {
                        self.push(self.d("E0103", t.pos, format!("`{}` is already defined", t.name)).symbol(&t.name));
                    } else {
                        self.types.insert(t.name.clone(), inner);
                        self.type_module.insert(t.name.clone(), self.module.clone());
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
                        let params: Vec<Ty> = d.params.iter().map(|x| self.resolve(&x.ty)).collect();
                        for (x, t) in d.params.iter().zip(&params) {
                            self.recommend(&x.name, x.pos, t);
                        }
                        let ret = d.ret.as_ref().map_or(Ty::Unit, |r| self.resolve(r));
                        for n in &d.needs {
                            self.check_need(n);
                        }
                        let needs = d.needs.iter().map(|n| n.name.clone()).collect();
                        let dup = self.fns.contains_key(&d.name) || builtin(&d.name).is_some() || reserved.contains(&d.name.as_str());
                        if dup || self.types.contains_key(&d.name) {
                            self.push(self.d("E0103", d.pos, format!("`{}` is already defined", d.name)).symbol(&d.name));
                        } else {
                            self.fns.insert(d.name.clone(), Sig { params, ret, needs, module: self.module.clone() });
                        }
                    }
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
    }

    pub(super) fn declare_records(&mut self, p: &Program, reserved: &[&str]) {
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                let Item::Record(r) = item else { continue };
                if reserved.contains(&r.name.as_str()) || self.types.contains_key(&r.name) || self.records.contains_key(&r.name) {
                    self.push(self.d("E0103", r.pos, format!("`{}` is already defined", r.name)).symbol(&r.name));
                } else {
                    self.records.insert(r.name.clone(), vec![]);
                    self.type_module.insert(r.name.clone(), self.module.clone());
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
                for fd in &r.fields {
                    let t = self.resolve(&fd.ty);
                    self.recommend(&fd.name, fd.pos, &t);
                    if fields.iter().any(|(n, _)| *n == fd.name) {
                        self.push(self.d("E0103", fd.pos, format!("field `{}` is already defined", fd.name)));
                    }
                    fields.push((fd.name.clone(), t));
                }
                self.records.insert(r.name.clone(), fields);
            }
        }
    }

    pub(super) fn declare_contracts(&mut self, p: &Program, reserved: &[&str]) {
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                let Item::Contract(c) = item else { continue };
                if self.taken(&c.name, reserved) {
                    self.push(self.d("E0103", c.pos, format!("`{}` is already defined", c.name)).symbol(&c.name));
                    continue;
                }
                if let Some(l) = layer_of(&self.module).filter(|l| !["domain", "application"].contains(l)) {
                    self.push(self.d("E0502", c.pos, format!("contracts belong in domain or application, not {l}")).symbol(&c.name));
                }
                let mut ops = HashMap::new();
                for o in &c.ops {
                    let sig = self.op_sig(&o.params, &o.ret, vec![]);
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
                    self.push(self.d("E0103", i.pos, format!("`{}` is already defined", i.name)).symbol(&i.name));
                    continue;
                }
                if let Some(l) = layer_of(&self.module).filter(|l| !["infrastructure", "delivery"].contains(l)) {
                    self.push(self.d("E0502", i.pos, format!("implementations belong in infrastructure or delivery, not {l}")).symbol(&i.name));
                }
                let contract = self.contracts.get(&i.contract).cloned();
                match &contract {
                    None => self.push(self.d("E0102", i.contract_pos, format!("unknown contract `{}`", i.contract)).symbol(&i.contract)),
                    Some(c) => self.visible(&i.contract, &c.module, i.contract_pos),
                }
                let mut fns: HashMap<String, Sig> = HashMap::new();
                for f in &i.fns {
                    for n in &f.needs {
                        self.check_need(n);
                    }
                    let needs = f.needs.iter().map(|n| n.name.clone()).collect();
                    let sig = self.op_sig(&f.params, &f.ret, needs);
                    if fns.insert(f.name.clone(), sig.clone()).is_some() {
                        self.push(self.d("E0103", f.pos, format!("`{}` is already defined", f.name)));
                    }
                    if let Some(c) = &contract {
                        match c.ops.get(&f.name) {
                            None => self.push(self.d("E0603", f.pos, format!("`{}` is not an operation of `{}`", f.name, i.contract)).symbol(&f.name)),
                            Some(op) if op.params != sig.params || op.ret != sig.ret => {
                                self.push(self.d("E0603", f.pos, format!("`{}` does not match the signature in `{}`", f.name, i.contract)).symbol(&f.name))
                            }
                            Some(_) => {}
                        }
                    }
                }
                if let Some(c) = &contract {
                    let mut missing: Vec<&String> = c.ops.keys().filter(|o| !fns.contains_key(*o)).collect();
                    missing.sort();
                    for o in missing {
                        self.push(self.d("E0603", i.pos, format!("`{}` does not implement `{}.{o}`", i.name, i.contract)).symbol(&i.name));
                    }
                }
                self.impls.insert(i.name.clone(), ImplInfo { module: self.module.clone(), contract: i.contract.clone(), fns });
            }
        }
    }

    pub(super) fn op_sig(&mut self, params_decl: &[Param], ret: &Option<TypeRef>, needs: Vec<String>) -> Sig {
        let params: Vec<Ty> = params_decl.iter().map(|x| self.resolve(&x.ty)).collect();
        for (x, t) in params_decl.iter().zip(&params) {
            self.recommend(&x.name, x.pos, t);
        }
        let ret = ret.as_ref().map_or(Ty::Unit, |r| self.resolve(r));
        Sig { params, ret, needs, module: self.module.clone() }
    }

    /// RFC-023: a primitive that looks like money or an identifier suggests a domain type.
    pub(super) fn recommend(&mut self, name: &str, pos: Pos, ty: &Ty) {
        if self.module.starts_with("std.") || !matches!(ty, Ty::Int | Ty::Dec | Ty::Text) {
            return;
        }
        let n = name.to_lowercase();
        let money = ["price", "amount", "total", "cost", "balance", "fee", "tax", "salary"].iter().any(|k| n == *k || n.ends_with(&format!("_{k}")));
        let id = n == "id" || n.ends_with("_id");
        let advice = if money && matches!(ty, Ty::Int | Ty::Dec) { "Money (std.money)" } else if id { "a domain type such as `type CustomerId = integer`" } else { return };
        let msg = format!("`{name}` is {ty}; consider {advice}");
        self.push(Diagnostic::recommendation("R0701", &self.file, pos.line, pos.col, msg).symbol(name));
    }

    pub(super) fn known_need(&self, n: &str) -> bool {
        CAPS.contains(&n) || self.contracts.contains_key(n)
    }

    pub(super) fn check_need(&mut self, n: &Need) {
        if n.name == "Env" {
            self.raw_env("needs Env", n.pos);
        }
        if !self.known_need(&n.name) {
            self.push(self.d("E0303", n.pos, format!("unknown capability or contract `{}`", n.name)).symbol(&n.name));
        } else if let Some(m) = self.contracts.get(&n.name).map(|c| c.module.clone()) {
            self.visible(&n.name, &m, n.pos);
        }
    }

    pub(super) fn taken(&self, name: &str, reserved: &[&str]) -> bool {
        reserved.contains(&name)
            || self.types.contains_key(name)
            || self.fns.contains_key(name)
            || self.contracts.contains_key(name)
            || self.impls.contains_key(name)
            || CAPS.contains(&name)
    }
}
