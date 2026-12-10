use super::*;

impl Ck {
    /// `map|filter|all|any(xs, Class.fn)`: the callback is a function name, typed against the list's element type.
    /// Its `needs` are charged to the caller, so effects stay sound without effect polymorphism.
    pub(super) fn fn_arg(&mut self, name: &str, args: &[Expr], list: &Ty) -> Ty {
        let elem = match list {
            Ty::List(e) => (**e).clone(),
            Ty::Any => Ty::Any,
            t => {
                self.push(self.d("E0201", args[0].pos, format!("`{name}` takes a list, found {t}")));
                Ty::Any
            }
        };
        let at = args[1].pos;
        let hint = format!("pass a function name, e.g. `{name}(xs, Words.upper)`; Nerva has no lambdas");
        let ExprKind::Var { name: f } = &args[1].kind else {
            self.push(self.d("E0201", at, format!("`{name}` needs a function name as its second argument")).fix(hint));
            return Ty::Any;
        };
        let head = f.split('.').next().unwrap_or(f);
        if self.lookup(head).is_some() {
            self.push(self.d("E0201", at, format!("`{f}` is a local value, not a function")).symbol(f).fix(hint));
            return Ty::Any;
        }
        let Some(sig) = self.fns.get(f.as_str()).cloned() else {
            self.push(self.d("E0101", at, format!("unknown function `{f}`")).symbol(f).fix(hint));
            return Ty::Any;
        };
        let before = self.diags.len();
        self.use_fn(f, at, "fn_ref");
        self.visible(f, &sig.module, at);
        if self.diags.len() == before {
            self.private_check(f, &sig, at);
        }
        for cap in &sig.needs {
            self.need(cap, f, at);
        }
        if sig.params.len() != 1 {
            self.push(self.d("E0202", at, format!("`{f}` takes {} parameter(s), a callback takes 1", sig.params.len())).symbol(f).fix("the function must take one parameter"));
            return Ty::Any;
        }
        self.want(&elem, &sig.params[0], at);
        if name != "map" && !compat(&sig.ret, &Ty::Bool) {
            self.push(self.d("E0201", at, format!("`{name}` needs a function returning bool, `{f}` returns {}", sig.ret)).symbol(f));
        }
        match name {
            "map" => Ty::List(Box::new(sig.ret)),
            "filter" => Ty::List(Box::new(elem)),
            _ => Ty::Bool,
        }
    }
}
