use super::*;

impl Ck {
    pub(super) fn arity(&mut self, name: &str, args: &[Expr], n: usize, pos: Pos) -> bool {
        let ok = args.len() == n;
        if !ok {
            self.push(self.d("E0202", pos, format!("`{name}` takes {n} argument(s), found {}", args.len())).symbol(name));
        }
        ok
    }

    pub(super) fn call(&mut self, name: &str, args: &[Expr], pos: Pos) -> Ty {
        // `Child.f(...)` where an ancestor defines `f`: check against that definition, spell sites as written
        let written = name;
        let resolved = self.inherited_name(name);
        let name = resolved.as_deref().unwrap_or(name);
        let (at, kind) = self.callee_at.take().map_or((pos, "call"), |p| (p, "spawn"));
        // the callback of map/filter/all/any/fold is a function name, not a value: it is resolved in `fn_arg`
        let hof = FN_ARG_BUILTINS.contains(&name) && args.len() == fn_arg_arity(name) && !self.fns.contains_key(name);
        let cb = fn_arg_index(name);
        // the handler of tcp_serve/http_serve may be `Class.fn` (RFC-039): a name, not a field path
        let serve = handler_arg_index(name, args.len()).filter(|_| !self.fns.contains_key(name));
        let ats: Vec<Ty> = args
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let is_ref = matches!(&a.kind, ExprKind::Var { name: n } if n.contains('.') && self.lookup(n.split('.').next().unwrap_or(n)).is_none());
                if (hof && Some(i) == cb) || (Some(i) == serve && is_ref) { Ty::Any } else { self.expr(a) }
            })
            .collect();
        if hof {
            return self.fn_arg(name, args, &ats);
        }
        if kind == "spawn" {
            for (a, t) in args.iter().zip(&ats) {
                self.task_boundary(t, a.pos, "an argument");
            }
        }
        if let Some((recv, f)) = name.rsplit_once('.').filter(|_| !self.fns.contains_key(name)) {
            if let Some(t) = self.method_call(recv, f, args, &ats, pos, at, kind) {
                return t;
            }
        }
        if let Some((head, op)) = name.split_once('.').filter(|_| !self.fns.contains_key(name)) {
            if let Some(ci) = self.contracts.get(head).cloned() {
                self.visible(head, &ci.module, pos);
                self.need(head, name, pos);
                if ci.ops.contains_key(op) {
                    self.use_op(head, op, at, kind);
                }
                let Some(sig) = ci.ops.get(op) else {
                    self.push(self.d("E0101", pos, format!("`{head}` has no operation `{op}`")).symbol(name));
                    return Ty::Any;
                };
                if self.arity(name, args, sig.params.len(), pos) {
                    for ((a, t), p) in args.iter().zip(&ats).zip(&sig.params) {
                        self.want(t, p, a.pos);
                    }
                }
                return sig.ret.clone();
            }
            match ambient(head) {
                Some(cap) => {
                    let msg = format!("`{name}` reaches the outside world without a capability");
                    self.push(self.d("E0302", pos, msg).symbol(name).fix(format!("declare `needs {cap}` and use the {cap} capability's operation")));
                }
                None if self.kinds.get(head) == Some(&DeclKind::Infra) && self.infra_call(head, name, pos) => {}
                None => {
                    let mut d = self.d("E0101", pos, format!("unknown name `{name}`")).symbol(name);
                    if self.lookup(head).is_some() {
                        d = d.fix(format!("Nerva has no methods; call a plain function, e.g. `unwrap_or({head}, d)` instead of `{name}(...)`"));
                    }
                    self.push(d);
                }
            }
            return Ty::Any;
        }
        if name == "write_file" && self.read_locks > 0 {
            // shortcut: only a direct call is caught; a function called inside the block may still write
            self.push(self.d("E0802", pos, "`write_file` inside `with read`: a read lock only allows reading").symbol(name).fix("use `with write` for the block that writes"));
        }
        match name {
            "join" => {
                if !self.arity(name, args, 1, pos) {
                    return Ty::Any;
                }
                return match &ats[0] {
                    Ty::Task(t) => (**t).clone(),
                    Ty::Any => Ty::Any,
                    t => {
                        self.push(self.d("E0201", args[0].pos, format!("`join` waits for a Task, found {t}")));
                        Ty::Any
                    }
                };
            }
            "Some" | "Ok" | "Err" => {
                if !self.arity(name, args, 1, pos) {
                    return Ty::Any;
                }
                let a = Box::new(ats[0].clone());
                return match name {
                    "Some" => Ty::Opt(a),
                    "Ok" => Ty::Res(a, Box::new(Ty::Any)),
                    _ => Ty::Res(Box::new(Ty::Any), a),
                };
            }
            "raw" => {
                if !self.arity(name, args, 1, pos) {
                    return Ty::Any;
                }
                return match &ats[0] {
                    Ty::Named(n) if self.types.contains_key(n) => self.types[n].clone(),
                    Ty::Any => Ty::Any,
                    t => {
                        self.push(self.d("E0201", args[0].pos, format!("`raw` unwraps a domain type, found {t}")));
                        Ty::Any
                    }
                };
            }
            _ => {}
        }
        if let Some(fields) = self.records.get(name).cloned() {
            let m = self.type_module[name].clone();
            self.visible(name, &m, pos);
            self.use_type(name, at, kind);
            if self.class_fields.contains_key(name) {
                self.construct(name, args, &ats, pos);
                return Ty::Named(name.into());
            }
            if self.arity(name, args, fields.len(), pos) {
                for ((a, t), (_, ft)) in args.iter().zip(&ats).zip(&fields) {
                    self.want(t, ft, a.pos);
                }
            }
            return Ty::Named(name.into());
        }
        if let Some(inner) = self.types.get(name).cloned() {
            let m = self.type_module[name].clone();
            self.visible(name, &m, pos);
            self.use_type(name, at, kind);
            if self.arity(name, args, 1, pos) {
                self.want(&ats[0], &inner, args[0].pos);
            }
            return Ty::Named(name.into());
        }
        let Some(sig) = self.fns.get(name).cloned().or_else(|| builtin(name)) else {
            self.push(self.d("E0101", pos, format!("unknown function `{name}`")).symbol(name));
            return Ty::Any;
        };
        let before = self.diags.len();
        if self.fns.contains_key(name) {
            if written != name {
                self.use_type(written.split('.').next().unwrap_or(written), at, kind);
                let f = name.rsplit('.').next().unwrap_or(name);
                let fat = Pos { line: at.line, col: at.col + written.chars().count() as u32 - f.chars().count() as u32 };
                let s = self.site(fat, f.chars().count() as u32, kind);
                self.refs.add(format!("fn:{name}"), s);
            } else {
                self.use_fn(name, at, kind);
            }
        }
        if matches!(name, "http_serve" | "tcp_serve") && !self.external {
            self.serve_handler(name, args);
        }
        self.visible(name, &sig.module, pos);
        self.concrete_call(name, &sig, pos);
        if self.diags.len() == before {
            self.private_check(name, &sig, pos);
        }
        if sig.module.is_empty() && RAW_ENV.contains(&name) {
            self.raw_env(name, pos);
        }
        for cap in &sig.needs {
            self.need(cap, name, pos);
        }
        if self.arity(name, args, sig.params.len(), pos) {
            for ((a, t), p) in args.iter().zip(&ats).zip(&sig.params) {
                self.want(t, p, a.pos);
            }
        }
        // list built-ins return the element type of their argument, which a signature cannot say
        match (name, ats.first(), ats.get(1)) {
            ("append", Some(Ty::List(e)), Some(x)) => Ty::List(Box::new(join((**e).clone(), x.clone()))),
            ("concat", Some(Ty::List(a)), Some(Ty::List(b))) => Ty::List(Box::new(join((**a).clone(), (**b).clone()))),
            ("slice" | "reverse", Some(t @ Ty::List(_)), _) => t.clone(),
            ("get", Some(Ty::List(e)), _) => Ty::Opt(e.clone()),
            _ => sig.ret,
        }
    }

    /// E0616: layered code reaches a plain class of a package, the prelude or an unlayered module only through a contract.
    /// A usecase, infra or host has its own codes; a class of the caller's own module is a helper.
    fn concrete_call(&mut self, name: &str, sig: &Sig, pos: Pos) {
        let Ctx::Fn { class, .. } = self.ctx.clone() else { return };
        let callee = name.split('.').next().unwrap_or(name);
        let layered = layer_of(&self.module).is_some_and(|l| LAYERS.contains(&l));
        let concrete = self.external_modules.contains(&sig.module) || layer_of(&sig.module).is_none();
        if self.external || !layered || !concrete || class == callee || sig.module == self.module || sig.module.is_empty() || self.kinds.get(callee).is_some_and(|k| !k.is_class()) {
            return;
        }
        let msg = format!("`{name}` calls the concrete class `{callee}` from `{}`: reach it through a contract", self.module);
        self.push(self.d("E0616", pos, msg).symbol(name).fix(format!("declare a contract for `{callee}` in `usecase/`, implement it in an `infra`, `needs` it and `bind` it in the composition")));
    }

    /// E0609 when a `private` or `protected` function is used outside its class (or that class's `test for`).
    pub(super) fn private_check(&mut self, name: &str, sig: &Sig, pos: Pos) {
        let before = self.diags.len();
        self.visibility_check(name, sig, pos);
        if self.diags.len() == before {
            self.kind_check(name, sig, pos);
        }
    }

    /// RFC-038 D3: an `infra` is reached through its contract. Reports E0505 (any caller) or E0506 (another infra)
    /// for a direct call and returns true; false when the call is the infra's own or from a test (plain E0101).
    fn infra_call(&mut self, head: &str, name: &str, pos: Pos) -> bool {
        let fix = "bind the contract and call `Contract.op(...)`; an infra is reached through `needs` and `bind`";
        let class = match self.ctx.clone() {
            Ctx::Fn { class, .. } => class,
            Ctx::Test { .. } => {
                let msg = format!("`{name}` calls infra `{head}` directly: an infra is tested through its contract");
                self.push(self.d("E0505", pos, msg).symbol(name).fix("in the test, `bind Contract to Infra` and call `Contract.op(...)`"));
                return true;
            }
        };
        if class == head {
            return false;
        }
        if self.kinds.get(&class) == Some(&DeclKind::Infra) {
            self.push(self.d("E0506", pos, format!("infra `{class}` calls infra `{head}` (`{name}`): an infra never calls another infra")).symbol(name).fix(fix));
        } else {
            self.push(self.d("E0505", pos, format!("`{name}` calls infra `{head}` directly: an infra is reached through its contract")).symbol(name).fix(fix));
        }
        true
    }

    /// RFC-038 D3, D3.1, D4: who may call a usecase or a host. Tests and usecases call any public usecase function;
    /// composition functions and the `start` function only `run` (E0515); other layered code none (E0514); unlayered
    /// code is free. A host is called only by `start`, composition and tests (E0514), calls only a usecase's `run`
    /// and no plain class function that declares `needs` (E0515).
    fn kind_check(&mut self, name: &str, sig: &Sig, pos: Pos) {
        let Ctx::Fn { name: caller, class, .. } = self.ctx.clone() else { return };
        let (callee_kind, caller_kind) = (self.kinds.get(&sig.class).copied(), self.kinds.get(&class).copied());
        let layer = layer_of(&self.module);
        let by_composition = layer == Some(COMPOSITION) || self.starts.contains(&caller);
        match callee_kind {
            Some(DeclKind::Host) if class != sig.class => {
                if !by_composition {
                    self.push(self.d("E0514", pos, format!("`{caller}` calls host function `{name}`: a host is called only by `start` and tests")).symbol(name).fix("start it from composition: `start <Host>`"));
                } else if !name.ends_with(".run") {
                    self.push(self.d("E0515", pos, format!("`{caller}` calls `{name}`; composition and `start` may call only a host's `run`")).symbol(name).fix(format!("go through the host's `run`: call `{}.run`", sig.class)));
                }
            }
            Some(DeclKind::Usecase) => {
                if caller_kind == Some(DeclKind::Usecase) {
                } else if caller_kind == Some(DeclKind::Host) {
                    if !name.ends_with(".run") {
                        self.push(self.d("E0515", pos, format!("host `{class}` calls usecase function `{name}`; a host may call only a usecase's `run`")).symbol(name).fix(format!("go through the usecase's `run`: call `{}.run`", sig.class)));
                    }
                } else if by_composition {
                    if !name.ends_with(".run") {
                        self.push(self.d("E0515", pos, format!("`{caller}` calls `{name}`; composition and `start` may call only a usecase's `run`")).symbol(name).fix(format!("go through the usecase's `run`: call `{}.run`", sig.class)));
                    }
                } else if layer.is_some_and(|l| LAYERS.contains(&l)) {
                    self.push(self.d("E0514", pos, format!("`{caller}` calls usecase function `{name}`; only another usecase, a composition function or a test may")).symbol(name).fix("call it from another usecase, a composition function, or move the call into a usecase"));
                }
            }
            None if caller_kind == Some(DeclKind::Host) && !sig.class.is_empty() && !sig.needs.is_empty() => {
                let msg = format!("host `{class}` calls `{name}`, which declares `needs {}`: a host calls no plain class function that needs a capability", sig.needs.join(", "));
                self.push(self.d("E0515", pos, msg).symbol(name).fix("call a usecase's `run` and let the usecase hold the logic"));
            }
            _ => {}
        }
    }

    fn visibility_check(&mut self, name: &str, sig: &Sig, pos: Pos) {
        if !sig.visibility.is_public() && !self.may_use(sig.visibility, &sig.class) {
            let (c, v) = (&sig.class, sig.visibility.keyword());
            if sig.visibility == Visibility::Protected {
                self.push(self.d("E0609", pos, format!("`{name}` is protected; only class `{c}`, its descendants and their tests may use it")).symbol(name).fix(format!("make `{name}` public by removing `protected`, or call it from `{c}`, a class that extends it, or their `test for`")));
            } else {
                self.push(self.d("E0609", pos, format!("`{name}` is {v} to class `{c}`")).symbol(name).fix(format!("make `{name}` public by removing `{v}`, or call it from `{c}` or its `test for {c}`")));
            }
        }
    }
}
