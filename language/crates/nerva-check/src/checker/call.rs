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
        let (at, kind) = self.callee_at.take().map_or((pos, "call"), |p| (p, "spawn"));
        // the callback of map/filter/all/any is a function name, not a value: it is resolved in `fn_arg`
        let hof = FN_ARG_BUILTINS.contains(&name) && args.len() == 2 && !self.fns.contains_key(name);
        let ats: Vec<Ty> = args.iter().enumerate().map(|(i, a)| if hof && i == 1 { Ty::Any } else { self.expr(a) }).collect();
        if hof {
            return self.fn_arg(name, args, &ats[0]);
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
                    Ty::Named(n) => self.types[n].clone(),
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
            self.use_fn(name, at, kind);
        }
        if name == "http_serve" && !self.external {
            self.http_handler(args);
        }
        self.visible(name, &sig.module, pos);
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

    /// E0609 when a `private` function is used outside its class (or that class's `test for`).
    pub(super) fn private_check(&mut self, name: &str, sig: &Sig, pos: Pos) {
        let caller = match &self.ctx {
            Ctx::Fn { class, .. } => Some(class.clone()),
            Ctx::Test { target, .. } => target.clone(),
        };
        if sig.private && caller.as_deref() != Some(sig.class.as_str()) {
            let c = &sig.class;
            self.push(self.d("E0609", pos, format!("`{name}` is private to class `{c}`")).symbol(name).fix(format!("make `{name}` public by removing `private`, or call it from `{c}` or its `test for {c}`")));
        }
    }
}
