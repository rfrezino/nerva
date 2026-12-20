use super::*;

impl Ck {
    pub(super) fn check_fn(&mut self, d: &FnDecl) {
        self.in_fn = d.name.clone();
        if let Some(sig) = self.fns.get(&d.name).cloned() {
            let class = d.name.split('.').next().unwrap_or_default().to_string();
            self.check_fn_sig(d, sig, class);
        }
    }

    pub(super) fn check_fn_sig(&mut self, d: &FnDecl, sig: Sig, class: String) {
        self.tparams = d.type_params.clone();
        self.check_fn_body(d, sig, class);
        self.tparams.clear();
    }

    fn check_fn_body(&mut self, d: &FnDecl, sig: Sig, class: String) {
        if d.foreign.is_some() {
            return; // no body to check; `structure` validates the declaration
        }
        self.self_sites = d.self_sites.clone();
        self.ctx = Ctx::Fn { name: d.name.clone(), class, needs: sig.needs.clone(), ret: sig.ret.clone() };
        let mut scope = HashMap::new();
        for (p, t) in d.params.iter().zip(&sig.params) {
            scope.insert(p.name.clone(), t.clone());
            self.decl_local(&p.name, p.pos, "parameter");
        }
        self.scopes = vec![scope];
        let got = self.block(&d.body);
        if d.body.tail.is_none() && got == Ty::Unit && !matches!(sig.ret, Ty::Unit | Ty::Any) {
            let msg = format!("fn `{}` returns {} but its body ends with a statement, not a value", d.name, sig.ret);
            self.push(self.d("E0201", d.body.end, msg).fix("the last line of the body is the value: after a `for` loop or an `if` with no `else`, write the result on its own last line"));
            return;
        }
        let pos = d.body.tail.as_ref().map_or(d.pos, |t| t.pos);
        self.want(&got, &sig.ret, pos);
    }

    pub(super) fn block(&mut self, b: &Block) -> Ty {
        self.scopes.push(HashMap::new());
        for (i, s) in b.stmts.iter().enumerate() {
            self.stmt(s);
            if let Stmt::Return { pos, .. } | Stmt::Continue { pos } | Stmt::Break { pos } = s {
                if i + 1 < b.stmts.len() || b.tail.is_some() {
                    let w = match s {
                        Stmt::Continue { .. } => "continue",
                        Stmt::Break { .. } => "break",
                        _ => "return",
                    };
                    self.push(Diagnostic::warning("W0716", &self.file, pos.line, pos.col, format!("the code after this `{w}` never runs")).fix(format!("remove it, or move the `{w}` below it")));
                }
            }
        }
        // a block that ends in `return` never yields a value of its own, so it fits any branch type
        let ends_in_return = b.tail.is_none() && matches!(b.stmts.last(), Some(Stmt::Return { .. } | Stmt::Continue { .. } | Stmt::Break { .. }));
        let t = b.tail.as_ref().map_or(if ends_in_return { Ty::Any } else { Ty::Unit }, |e| self.expr(e));
        self.scopes.pop();
        t
    }

    pub(super) fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Return { pos, value } => {
                let ret = if let Ctx::Fn { ret, .. } = &self.ctx { ret.clone() } else { Ty::Any };
                let (t, at) = match value {
                    Some(v) => (self.expr(v), v.pos),
                    None => (Ty::Unit, *pos),
                };
                self.want(&t, &ret, at);
            }
            // `lower` rewrites it before a program is checked
            Stmt::When { .. } => {}
            Stmt::Continue { .. } | Stmt::Break { .. } => {}
            Stmt::Defer { body, .. } => {
                self.block(body);
            }
            Stmt::Let { name, pos, mutable, ty, value } => {
                let mut t = self.expr(value);
                if let Some(r) = ty {
                    // the annotation types an empty list or `MapOps.new()` and is checked against the value
                    let want = self.resolve(r);
                    self.want(&t, &want, value.pos);
                    t = want;
                }
                self.decl_local(name, *pos, "local");
                self.bind(name, t);
                if *mutable {
                    self.mark_mut(name);
                }
            }
            Stmt::Assign { target, value, .. } => self.assign(target, value),
            Stmt::Expr { expr } => {
                if matches!(self.expr(expr), Ty::Res(..)) {
                    self.push(self.d("E0204", expr.pos, "a Result must be handled, not ignored").fix("match on it, or propagate with `?`"));
                }
            }
            Stmt::For { var, var_pos, iter, body, .. } => {
                let elem = match self.expr(iter) {
                    Ty::List(e) => *e,
                    Ty::Any => Ty::Any,
                    other => {
                        self.push(self.d("E0201", iter.pos, format!("expected a List, found {other}")));
                        Ty::Any
                    }
                };
                self.scopes.push(HashMap::new());
                self.decl_local(var, *var_pos, "local");
                self.bind(var, elem);
                if matches!(self.block(body), Ty::Res(..)) {
                    let pos = body.tail.as_ref().map_or(body.pos, |t| t.pos);
                    self.push(self.d("E0204", pos, "a Result must be handled, not ignored").fix("match on it, or propagate with `?`"));
                }
                self.scopes.pop();
            }
            Stmt::Assert { expr, .. } => {
                let t = self.expr(expr);
                self.want(&t, &Ty::Bool, expr.pos);
            }
            Stmt::Bind { pos, cap, cap_pos, provider: prov, provider_pos, args } => {
                let ats: Vec<Ty> = args.iter().map(|a| self.expr(a)).collect();
                if !matches!(self.ctx, Ctx::Test { .. }) {
                    self.push(self.d("E0404", *pos, "`bind` is only allowed inside a test"));
                    return;
                }
                if self.contracts.contains_key(cap) {
                    self.use_type(cap, *cap_pos, "bind");
                }
                if self.impls.contains_key(prov) {
                    self.use_type(prov, *provider_pos, "bind");
                }
                if !self.known_need(cap) {
                    self.push(self.d("E0303", *cap_pos, format!("unknown capability or contract `{cap}`")).symbol(cap));
                    return;
                }
                if let Some(ii) = self.impls.get(prov).cloned() {
                    self.visible(prov, &ii.module, *pos);
                    if !ii.contracts.contains(cap) {
                        self.push(self.d("E0402", *pos, format!("`{prov}` satisfies `{}`, not `{cap}`", ii.contracts.join("`, `"))).symbol(prov).fix(format!("bind `{cap}` to one of its providers{}", self.bindable(cap))));
                    } else if !args.is_empty() {
                        self.push(self.d("E0202", *pos, format!("`{prov}` takes no arguments")));
                    }
                    if let Ctx::Test { bound, .. } = &mut self.ctx {
                        bound.push(cap.clone());
                    }
                    return;
                }
                match provider(prov) {
                    Some((c, params)) if c == cap => {
                        if params.len() != args.len() {
                            self.push(self.d("E0202", *pos, format!("`{prov}` takes {} argument(s)", params.len())));
                        } else {
                            for ((a, t), p) in args.iter().zip(&ats).zip(&params) {
                                self.want(t, p, a.pos);
                            }
                        }
                    }
                    other => {
                        let fix = match other {
                            Some((c, params)) => {
                                let args = if params.is_empty() { String::new() } else { "(...)".to_string() };
                                format!("`{prov}` is a double for `{c}`: write `bind {c} to {prov}{args}`; a contract such as `{cap}` that runs on `{c}` needs no bind of its own")
                            }
                            None => format!("bind `{cap}` to one of its providers{}", self.bindable(cap)),
                        };
                        self.push(self.d("E0402", *pos, format!("`{prov}` is not a provider of {cap}")).symbol(prov).fix(fix));
                    }
                }
                if let Ctx::Test { bound, .. } = &mut self.ctx {
                    bound.push(cap.clone());
                }
            }
        }
    }
}
