use super::*;

fn arity3(name: &str) -> bool {
    matches!(name, "find_by" | "filter_by" | "remove_by" | "replace_by")
}

impl Ck {
    /// The signature of a function named as a callback. A generic function (RFC-059) has no arguments to bind its type
    /// parameters from here, so each one reads as `Any`.
    fn callback_sig(&self, f: &str) -> Option<Sig> {
        let mut sig = self.fns.get(f).cloned()?;
        if sig.params.iter().chain([&sig.ret]).any(has_param) {
            let none = HashMap::new();
            sig.params = sig.params.iter().map(|t| subst(t, &none)).collect();
            sig.ret = subst(&sig.ret, &none);
        }
        Some(sig)
    }

    /// `map|filter|all|any(xs, Class.fn)` and `fold(xs, init, Class.fn)`: the callback is a function name, typed against
    /// the list's element type (and the accumulator for `fold`). Its `needs` are charged to the caller, so effects
    /// stay sound without effect polymorphism.
    pub(super) fn fn_arg(&mut self, name: &str, args: &[Expr], ats: &[Ty]) -> Ty {
        let full = name;
        if matches!(full, "RouteOps.get" | "RouteOps.post" | "RouteOps.put" | "RouteOps.patch" | "RouteOps.delete") {
            return self.route_handler(args, ats);
        }
        if full == "RouteOps.on_error" {
            return self.route_errors(args, ats);
        }
        let name = name.rsplit('.').next().unwrap_or(name); // `Lists.sort_by` is checked as `sort_by`
        let ci = fn_arg_index(full).unwrap_or(1);
        let want_params = ci;
        let list = &ats[0];
        let mut ok = Ty::Any;
        let elem = match list {
            Ty::Res(o, e) if name == "map_err" => {
                ok = (**o).clone();
                (**e).clone()
            }
            Ty::List(_) if name == "map_err" => {
                self.push(self.d("E0201", args[0].pos, "`map_err` takes a Result, found a list"));
                Ty::Any
            }
            _ if name == "map_err" && !matches!(list, Ty::Any) => {
                self.push(self.d("E0201", args[0].pos, format!("`map_err` takes a Result, found {list}")));
                Ty::Any
            }
            Ty::List(e) => (**e).clone(),
            Ty::Any => Ty::Any,
            t => {
                self.push(self.d("E0201", args[0].pos, format!("`{name}` takes a list, found {t}")));
                Ty::Any
            }
        };
        let at = args[ci].pos;
        let example = if name == "try_fold" { "ListOps.try_fold(rows, [], Rows.add)".to_string() } else if name == "map_with" { "ListOps.map_with(keys, totals, Report.line)".to_string() } else if name == "map_err" { "ResultOps.map_err(read_file(p), AppErrors.from_io)".to_string() } else if name == "fold" { "fold(xs, 0, Sum.add)".to_string() } else if arity3(name) { format!("{name}(xs, Task.id_of, 7)") } else { format!("{name}(xs, Words.upper)") };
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
        // `Record.field` is the function that reads that field of a record
        let field_sig = f.split_once('.').filter(|(rec, _)| !self.fns.contains_key(f.as_str()) && !self.class_fields.contains_key(*rec)).and_then(|(rec, field)| {
            let ty = self.records.get(rec)?.iter().find(|(n, _)| n == field)?.1.clone();
            Some(Sig { params: vec![Ty::Named(rec.to_string())], ret: ty, needs: vec![], module: String::new(), visibility: nerva_parser::Visibility::Public, class: String::new() })
        });
        let is_field = field_sig.is_some();
        let Some(sig) = field_sig.or_else(|| self.callback_sig(f.as_str())) else {
            self.push(self.d("E0101", at, format!("unknown function `{f}`")).symbol(f).fix(hint));
            return Ty::Any;
        };
        if !is_field {
            let before = self.diags.len();
            self.use_fn(f, at, "fn_ref");
            self.visible(f, &sig.module, at);
            if self.diags.len() == before {
                self.private_check(f, &sig, at);
            }
            for cap in &sig.needs {
                self.need(cap, f, at);
            }
        }
        if sig.params.len() != want_params {
            self.push(self.d("E0202", at, format!("`{f}` takes {} parameter(s), a callback takes {want_params}", sig.params.len())).symbol(f).fix(format!("the function must take {want_params} parameter(s)")));
            return Ty::Any;
        }
        if name == "try_fold" {
            // step(acc, elem) -> Result<acc, E>; the whole call is that Result
            self.want(&ats[1], &sig.params[0], at);
            self.want(&elem, &sig.params[1], at);
            match &sig.ret {
                Ty::Res(a, _) => {
                    self.want(a, &sig.params[0], at);
                }
                Ty::Any => {}
                r => self.push(self.d("E0201", at, format!("`try_fold` needs a function returning a Result, `{f}` returns {r}")).symbol(f)),
            }
            return sig.ret;
        }
        if name == "map_with" {
            // f(context, elem) -> U
            self.want(&ats[1], &sig.params[0], at);
            self.want(&elem, &sig.params[1], at);
            return Ty::List(Box::new(sig.ret));
        }
        if name == "fold" {
            // callback(acc, elem) -> acc
            self.want(&ats[1], &sig.params[0], at);
            self.want(&elem, &sig.params[1], at);
            self.want(&sig.ret, &sig.params[0], at);
            return sig.ret;
        }
        self.want(&elem, &sig.params[0], at);
        if name == "map_err" {
            return Ty::Res(Box::new(ok), Box::new(sig.ret));
        }
        if matches!(name, "group_by" | "count_by") {
            // key(elem) -> a Map key; the result groups the elements (or counts them) by it
            let key = sig.ret.clone();
            if !self.key_type(&key) {
                self.push(self.d("E0201", at, format!("`{name}` needs a function returning integer, text, bool, an enum, a record of those or an alias of one, `{f}` returns {key}")).symbol(f));
                return Ty::Any;
            }
            return Ty::Map(Box::new(key), Box::new(if name == "group_by" { Ty::List(Box::new(elem)) } else { Ty::Int }));
        }
        if matches!(name, "sort_by" | "sort_by_desc" | "find_by" | "filter_by" | "remove_by" | "replace_by") {
            // key(elem) -> an integer, text, bool or domain type; the third argument is a key to compare, or the replacing element
            let key = sig.ret.clone();
            let sorts = name.starts_with("sort_by");
            let ordered = matches!(&key, Ty::Int | Ty::Text | Ty::Any) || (sorts && matches!(&key, Ty::Dec)) || matches!(&key, Ty::Named(n) if self.types.contains_key(n));
            if !ordered && (sorts || !matches!(&key, Ty::Bool | Ty::Named(_))) {
                self.push(self.d("E0201", at, format!("`{name}` needs a function returning integer or text{}, `{f}` returns {key}", if sorts { " (or decimal)" } else { " (or bool, a domain type)" })).symbol(f));
                return Ty::Any;
            }
            match name {
                "find_by" | "filter_by" | "remove_by" => {
                    self.want(&ats[2], &key, args[2].pos);
                }
                "replace_by" => {
                    self.want(&ats[2], &elem, args[2].pos);
                }
                _ => {}
            }
            return match name {
                "find_by" => Ty::Opt(Box::new(elem)),
                _ => Ty::List(Box::new(elem)),
            };
        }
        if name != "map" && !compat(&sig.ret, &Ty::Bool) {
            self.push(self.d("E0201", at, format!("`{name}` needs a function returning bool, `{f}` returns {}", sig.ret)).symbol(f));
        }
        match name {
            "map" => Ty::List(Box::new(sig.ret)),
            "filter" => Ty::List(Box::new(elem)),
            _ => Ty::Bool,
        }
    }

    /// The handler of `tcp_serve|http_serve(port, handler, limit)` (RFC-039): `Class.fn` is a checked function reference
    /// (existence, visibility, layer rules, `needs`, signature); a text literal is E0613.
    pub(super) fn serve_handler(&mut self, name: &str, args: &[Expr]) {
        let Some(h) = args.get(1) else { return };
        let at = h.pos;
        match &h.kind {
            ExprKind::Str { .. } => {
                let msg = format!("server handler is a text literal: `{name}` takes a function reference");
                self.push(self.d("E0613", at, msg).fix(format!("use `Class.fn` without quotes, e.g. `{name}(port, Server.handle, 0)`")));
            }
            ExprKind::Var { name: f } if f.contains('.') && self.lookup(f.split('.').next().unwrap_or(f)).is_none() => {
                let hint = format!("pass a function name, e.g. `{name}(port, Server.handle, 0)`");
                let Some(sig) = self.callback_sig(f.as_str()) else {
                    self.push(self.d("E0101", at, format!("unknown function `{f}`")).symbol(f).fix(hint));
                    return;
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
                if self.diags.len() == before {
                    if let Ctx::Fn { class, .. } = self.ctx.clone() {
                        if self.kinds.get(&class) == Some(&DeclKind::Host) && sig.class != class && !(self.kinds.get(&sig.class) == Some(&DeclKind::Usecase) && f.ends_with(".run")) {
                            let msg = format!("host `{class}` names `{f}` as a server handler; a host may reference only its own function or a usecase's `run`");
                            self.push(self.d("E0515", at, msg).symbol(f).fix("go through a usecase's `run` and name it as the handler"));
                        }
                    }
                }
                let (n, ret) = if name == "tcp_serve" { (1..=1, Ty::Text) } else { (3..=5, Ty::Named("HttpResponse".into())) };
                if !n.contains(&sig.params.len()) {
                    let want = if name == "tcp_serve" { "1 parameter (line: text)" } else { "3 to 5 parameters (method, path, body, auth, query: text)" };
                    self.push(self.d("E0202", at, format!("`{f}` takes {} parameter(s), a `{name}` handler takes {want}", sig.params.len())).symbol(f).fix(format!("the function must take {want}")));
                    return;
                }
                for p in &sig.params {
                    self.want(p, &Ty::Text, at);
                }
                self.want(&sig.ret, &ret, at);
            }
            _ => {
                let s = self.site(at, 1, "unresolved_handler");
                self.refs.unresolved_handlers.push(s);
            }
        }
    }

    /// The function a route names, resolved like a callback: exists, visible.
    fn route_fn(&mut self, arg: &Expr, hint: &str) -> Option<(String, Sig)> {
        let at = arg.pos;
        let ExprKind::Var { name: f } = &arg.kind else {
            self.push(self.d("E0201", at, "a route names its handler as a function, not a value").fix(hint.to_string()));
            return None;
        };
        if self.lookup(f.split('.').next().unwrap_or(f)).is_some() {
            self.push(self.d("E0201", at, format!("`{f}` is a local value, not a function")).symbol(f).fix(hint.to_string()));
            return None;
        }
        let Some(sig) = self.callback_sig(f.as_str()) else {
            self.push(self.d("E0101", at, format!("unknown function `{f}`")).symbol(f).fix(hint.to_string()));
            return None;
        };
        let before = self.diags.len();
        self.use_fn(f, at, "fn_ref");
        self.visible(f, &sig.module, at);
        if self.diags.len() == before {
            self.visibility_check(f, &sig, at); // naming a usecase is what a route table is for: only calling is restricted (E0514)
        }
        // a route table is data: the host that dispatches it declares the `needs` of the handlers
        Some((f.clone(), sig))
    }

    /// `RouteOps.get|post|put|patch|delete(path: "/items/:id", handler: GetItem.run, description: "Reads one item", status: 200, raw: false)`: the path is a literal, every `:name` in it is
    /// a parameter of the handler (text or integer), the other parameters are the bearer `Token` and at most one body (E0630 to E0632).
    fn route_handler(&mut self, args: &[Expr], ats: &[Ty]) -> Ty {
        self.want(&ats[0], &Ty::Text, args[0].pos);
        self.want(&ats[2], &Ty::Text, args[2].pos);
        self.want(&ats[3], &Ty::Int, args[3].pos);
        self.want(&ats[4], &Ty::Bool, args[4].pos);
        let route = Ty::Named("RouteEntry".into());
        let ExprKind::Str { value: path } = &args[0].kind else {
            self.push(self.d("E0630", args[0].pos, "a route path is a text literal: the toolchain reads it to list the routes and check the handler").fix("write the path in quotes, e.g. `RouteOps.get(path: \"/items/:id\", handler: GetItem.run, description: \"Reads one item\", status: 200, raw: false)`"));
            return route;
        };
        let Some((f, sig)) = self.route_fn(&args[1], "pass a function name, e.g. `RouteOps.get(path: \"/items/:id\", handler: GetItem.run, description: \"Reads one item\", status: 200, raw: false)`") else { return route };
        let at = args[1].pos;
        let layered = layer_of(&self.module).is_some_and(|l| LAYERS.contains(&l));
        if layered && !(self.kinds.get(&sig.class) == Some(&DeclKind::Usecase) && f.ends_with(".run")) {
            self.push(self.d("E0515", at, format!("route handler `{f}`: in a layered project a route runs a usecase's `run`")).symbol(&f).fix("name a usecase's `run`; the usecase holds the logic and takes domain values"));
        }
        let names = self.fn_params.get(&f).cloned().unwrap_or_default();
        let wanted: Vec<&str> = path.split('/').filter_map(|s| s.strip_prefix(':')).map(|n| n.split('(').next().unwrap_or(n)).collect();
        for p in &wanted {
            match names.iter().position(|n| n == p) {
                None => self.push(self.d("E0631", args[0].pos, format!("route `{path}` takes `:{p}`, but `{f}` has no parameter `{p}` (its parameters: {})", names.join(", "))).symbol(&f).fix(format!("name a parameter of `{f}` like the path segment, or rename the segment"))),
                Some(i) => {
                    let ok = |t: &Ty| matches!(t, Ty::Text | Ty::Int | Ty::Any) || matches!(t, Ty::Named(n) if matches!(self.types.get(n), Some(Ty::Text | Ty::Int)));
                    if !ok(&sig.params[i]) {
                        self.push(self.d("E0632", at, format!("path parameter `{p}` of `{f}` is {}: a path segment is text or an integer (or an alias of one)", sig.params[i])).symbol(&f));
                    }
                }
            }
        }
        let body: Vec<&String> = names.iter().zip(&sig.params).filter(|(n, t)| !wanted.contains(&n.as_str()) && !matches!(t, Ty::Named(n) if n == "Token")).map(|(n, _)| n).collect();
        if body.len() > 1 {
            self.push(self.d("E0632", at, format!("`{f}` takes {} parameters that are neither in the path nor a `Token`: {}; a request has one body", body.len(), body.iter().map(|b| b.as_str()).collect::<Vec<_>>().join(", "))).symbol(&f).fix("take one record as the body"));
        }
        if !matches!(sig.ret, Ty::Res(..) | Ty::Any) {
            self.push(self.d("E0201", at, format!("route handler `{f}` must return a Result, it returns {}", sig.ret)).symbol(&f));
        }
        route
    }

    /// `RouteOps.on_error(routes, Replies.failure)`: `failure(e)` turns the handlers' error into an `HttpResponse`.
    fn route_errors(&mut self, args: &[Expr], ats: &[Ty]) -> Ty {
        self.want(&ats[0], &Ty::List(Box::new(Ty::Named("RouteEntry".into()))), args[0].pos);
        let Some((f, sig)) = self.route_fn(&args[1], "pass a function name, e.g. `RouteOps.on_error(routes, Replies.failure)`") else { return ats[0].clone() };
        let at = args[1].pos;
        if sig.params.len() != 1 {
            self.push(self.d("E0202", at, format!("`{f}` takes {} parameter(s), an error handler takes 1 (the error)", sig.params.len())).symbol(&f));
        }
        self.want(&sig.ret, &Ty::Named("HttpResponse".into()), at);
        ats[0].clone()
    }
}
