use super::*;

impl Ck {
    /// `map|filter|all|any(xs, Class.fn)` and `fold(xs, init, Class.fn)`: the callback is a function name, typed against
    /// the list's element type (and the accumulator for `fold`). Its `needs` are charged to the caller, so effects
    /// stay sound without effect polymorphism.
    pub(super) fn fn_arg(&mut self, name: &str, args: &[Expr], ats: &[Ty]) -> Ty {
        let ci = fn_arg_index(name).unwrap_or(1);
        let want_params = ci;
        let list = &ats[0];
        let elem = match list {
            Ty::List(e) => (**e).clone(),
            Ty::Any => Ty::Any,
            t => {
                self.push(self.d("E0201", args[0].pos, format!("`{name}` takes a list, found {t}")));
                Ty::Any
            }
        };
        let at = args[ci].pos;
        let example = if name == "fold" { "fold(xs, 0, Sum.add)".to_string() } else { format!("{name}(xs, Words.upper)") };
        let hint = format!("pass a function name, e.g. `{example}`; Nerva has no lambdas");
        if matches!(args[ci].kind, ExprKind::Str { .. }) {
            self.push(self.d("E0201", at, format!("`{name}` needs a function name, not a string literal")).fix(format!("drop the quotes: `{name}(xs, Validate.is_string)`")));
            return Ty::Any;
        }
        let ExprKind::Var { name: f } = &args[ci].kind else {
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
        if sig.params.len() != want_params {
            self.push(self.d("E0202", at, format!("`{f}` takes {} parameter(s), a callback takes {want_params}", sig.params.len())).symbol(f).fix(format!("the function must take {want_params} parameter(s)")));
            return Ty::Any;
        }
        if name == "fold" {
            // callback(acc, elem) -> acc
            self.want(&ats[1], &sig.params[0], at);
            self.want(&elem, &sig.params[1], at);
            self.want(&sig.ret, &sig.params[0], at);
            return sig.ret;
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
