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
        let an = self.arg_names.take();
        // `Child.f(...)` where an ancestor defines `f`: check against that definition, spell sites as written
        let written = name;
        // the `std_*` host primitives belong to the standard classes: a program reaches them through a contract (RFC-043)
        if name.starts_with("std_") && !self.module.starts_with("std.") {
            self.push(self.d("E0101", pos, format!("unknown function `{name}`")).symbol(name).fix("call the standard class instead, e.g. `Json.encode(v)`, `DateTime.add_days(d, 1)`; see `nerva docs syntax`"));
            return Ty::Any;
        }
        let resolved = self.inherited_name(name);
        let name = resolved.as_deref().unwrap_or(name);
        let (at, kind) = self.callee_at.take().map_or((pos, "call"), |p| (p, "spawn"));
        // the callback of map/filter/all/any/fold is a function name, not a value: it is resolved in `fn_arg`
        let hof = FN_ARG_BUILTINS.contains(&name) && args.len() == fn_arg_arity(name) && !self.fns.contains_key(name);
        let cb = fn_arg_index(name);
        // the handler of tcp_serve/http_serve may be `Class.fn` (RFC-039): a name, not a field path
        let serve = handler_arg_index(name, args.len()).filter(|_| !self.fns.contains_key(name));
        let ty_arg = type_arg_index(name).filter(|_| !self.fns.contains_key(name) && args.len() == 2);
        let ats: Vec<Ty> = args
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let is_ref = matches!(&a.kind, ExprKind::Var { name: n } if n.contains('.') && self.lookup(n.split('.').next().unwrap_or(n)).is_none());
                if (hof && Some(i) == cb) || (Some(i) == serve && is_ref) || Some(i) == ty_arg { Ty::Any } else { self.expr(a) }
            })
            .collect();
        if hof {
            // `Lists.sort_by` and the other keyed helpers are operations of the standard `Lists` contract (RFC-043)
            if let Some((head, op)) = name.split_once('.') {
                if let Some(ci) = self.contracts.get(head).cloned() {
                    self.visible(head, &ci.module, pos);
                    self.use_op(head, op, at, kind);
                }
            }
            return self.fn_arg(name, args, &ats);
        }
        if kind == "spawn" {
            for (a, t) in args.iter().zip(&ats) {
                self.task_boundary(t, a.pos, "an argument");
            }
        }
        if let Some((recv, f)) = name.rsplit_once('.').filter(|_| !self.fns.contains_key(name)) {
            self.arg_names = an.clone();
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
                // `MapOps` and `SetOps`: the result types come from the argument types (RFC-043)
                if matches!((head, ci.module.as_str()), ("MapOps", "std.map") | ("SetOps", "std.set")) {
                    return self.collection_op(name, head, op, args, &ats, pos);
                }
                if (head, op, ci.module.as_str()) == ("ListOps", "get_or", "std.list") && self.arity(name, args, 3, pos) {
                    let elem = match &ats[0] {
                        Ty::List(t) => (**t).clone(),
                        Ty::Any => Ty::Any,
                        t => {
                            self.push(self.d("E0201", args[0].pos, format!("`{name}` takes a list, found {t}")).symbol(name));
                            return Ty::Any;
                        }
                    };
                    self.want(&ats[1], &Ty::Int, args[1].pos);
                    self.want(&ats[2], &elem, args[2].pos);
                    return join(elem, ats[2].clone());
                }
                if matches!((head, ci.module.as_str()), ("OptionOps", "std.option") | ("ResultOps", "std.result")) {
                    return self.wrapper_op(name, head == "OptionOps", op, args, &ats, pos);
                }
                // the type-directed operations of the standard `Json` contract (RFC-043): the result type comes from a bare type name
                if head == "Json" && ci.module == "std.json" {
                    match op {
                        "encode" if self.arity(name, args, 1, pos) => {
                            self.json_form(&ats[0], args[0].pos);
                            return Ty::Text;
                        }
                        "decode" | "decode_list" if ty_arg.is_some() => return self.from_json(op, args, &ats),
                        _ => {}
                    }
                }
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
                        d = d.fix(format!("Nerva has no methods; call a plain function or a std contract op, e.g. `OptionOps.unwrap_or({head}, d)` instead of `{head}.unwrap_or(d)`"));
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
            let tps = self.generics.get(name).cloned();
            let mut bound = HashMap::new();
            if self.arity(name, args, fields.len(), pos) {
                if tps.is_some() {
                    fields.iter().zip(&ats).for_each(|((_, ft), t)| unify(ft, t, &mut bound));
                }
                for ((a, t), (_, ft)) in args.iter().zip(&ats).zip(&fields) {
                    self.want(t, &subst_if(tps.is_some(), ft, &bound), a.pos);
                }
            }
            return match tps {
                Some(ps) => Ty::Generic(name.into(), ps.iter().map(|p| bound.get(p).cloned().unwrap_or(Ty::Any)).collect()),
                None => Ty::Named(name.into()),
            };
        }
        if let Some(p) = self.variant_payload.get(name).cloned() {
            let inner: Vec<Ty> = p.iter().map(|t| self.resolve(t)).collect();
            let en = self.use_variant(name, pos);
            if self.arity(name, args, inner.len(), pos) {
                for ((t, want), a) in ats.iter().zip(&inner).zip(args) {
                    self.want(t, want, a.pos);
                }
            }
            return en;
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
            self.use_arg_names(name, an);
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
            self.serve_in_host(name, pos);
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
        // a generic function: bind its type parameters from the arguments, then check each argument against the result (RFC-059)
        let generic = sig.params.iter().chain([&sig.ret]).any(has_param);
        let mut bound = HashMap::new();
        if self.arity(name, args, sig.params.len(), pos) {
            if generic {
                sig.params.iter().zip(&ats).for_each(|(p, t)| unify(p, t, &mut bound));
            }
            for ((a, t), p) in args.iter().zip(&ats).zip(&sig.params) {
                self.want(t, &subst_if(generic, p, &bound), a.pos);
            }
        }
        // list built-ins return the element type of their argument, which a signature cannot say
        match (name, ats.first(), ats.get(1)) {
            ("append", Some(Ty::List(e)), Some(x)) => Ty::List(Box::new(join((**e).clone(), x.clone()))),
            ("concat", Some(Ty::List(a)), Some(Ty::List(b))) => Ty::List(Box::new(join((**a).clone(), (**b).clone()))),
            ("slice" | "reverse", Some(t @ Ty::List(_)), _) => t.clone(),
            ("get", Some(Ty::List(e)), _) => Ty::Opt(e.clone()),
            _ => subst_if(generic, &sig.ret, &bound),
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
        self.push(self.d("E0616", pos, msg).symbol(name).fix(format!("declare a contract for `{callee}` in `domain/`, implement it in an `infra`, `needs` it and `bind` it in the composition")));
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

    /// E0623: a server is the process boundary, so a layered or composition file starts one only from a `host`.
    fn serve_in_host(&mut self, name: &str, pos: Pos) {
        let in_host = self.in_fn.split('.').next().is_some_and(|c| matches!(self.kinds.get(c), Some(DeclKind::Host)));
        let layer = layer_of(&self.module);
        if in_host || !layer.is_some_and(|l| l == COMPOSITION || LAYERS.contains(&l)) {
            return;
        }
        let msg = format!("`{name}` starts a server outside a `host`; the entry point to the outside world is a `host`");
        self.push(self.d("E0623", pos, msg).symbol(name).fix("move it into a `host` in `host/` (`host Server { fn run() ... }`) and `start Server` in the composition"));
    }

    pub(super) fn visibility_check(&mut self, name: &str, sig: &Sig, pos: Pos) {
        if !sig.visibility.is_public() && !self.may_use(sig.visibility, &sig.class) {
            let (c, v) = (&sig.class, sig.visibility.keyword());
            if sig.visibility == Visibility::Protected {
                self.push(self.d("E0609", pos, format!("`{name}` is protected; only class `{c}`, its descendants and their tests may use it")).symbol(name).fix(format!("make `{name}` public by removing `protected`, or call it from `{c}`, a class that extends it, or their `test for`")));
            } else {
                self.push(self.d("E0609", pos, format!("`{name}` is {v} to class `{c}`")).symbol(name).fix(format!("make `{name}` public by removing `{v}`, or call it from `{c}` or its `test for {c}`")));
            }
        }
    }

    /// `Json.decode(raw, T)` and `Json.decode_list(raw, T)`: `T` is a type name written bare (RFC-043); the result is `Result<T, text>`.
    fn from_json(&mut self, name: &str, args: &[Expr], ats: &[Ty]) -> Ty {
        self.want(&ats[0], &Ty::Text, args[0].pos);
        let ExprKind::Var { name: tn } = &args[1].kind else {
            self.push(self.d("E0201", args[1].pos, format!("`{name}` takes a type name as its second argument, e.g. `{name}(raw, Task)`")).symbol(name));
            return Ty::Any;
        };
        if !(self.records.contains_key(tn) || self.types.contains_key(tn) || self.enums.contains_key(tn)) {
            self.push(self.d("E0102", args[1].pos, format!("unknown type `{tn}`")).symbol(tn));
            return Ty::Any;
        }
        let m = self.type_module[tn].clone();
        self.visible(tn, &m, args[1].pos);
        self.use_type(tn, args[1].pos, "type");
        let t = Ty::Named(tn.clone());
        self.json_form(&t, args[1].pos);
        let t = if name == "decode_list" { Ty::List(Box::new(t)) } else { t };
        Ty::Res(Box::new(t), Box::new(Ty::Text))
    }

    /// E0201 when a value of this type has no JSON form: a class instance, a `Secret`, a lock, a task or a `Result`.
    fn json_form(&mut self, t: &Ty, pos: Pos) {
        if let Some(bad) = self.json_blocker(t, &mut vec![]) {
            self.push(self.d("E0201", pos, format!("{bad} has no JSON form")).fix("JSON covers integer, decimal, text, bool, List, Option, records, enums and aliases of those"));
        }
    }

    fn json_blocker(&self, t: &Ty, seen: &mut Vec<String>) -> Option<String> {
        match t {
            Ty::Int | Ty::Dec | Ty::Text | Ty::Bool | Ty::Any => None,
            Ty::Bytes => Some("`bytes`".into()),
            Ty::List(e) | Ty::Opt(e) | Ty::Set(e) => self.json_blocker(e, seen),
            Ty::Map(k, _) if self.record_key(k) => Some("a Map keyed by a record (a JSON object key is text: use a Set of records, or key the Map by an id)".into()),
            Ty::Map(k, v) => self.json_blocker(k, seen).or_else(|| self.json_blocker(v, seen)),
            Ty::Named(n) if self.enums.get(n).is_some_and(|vs| vs.iter().any(|v| self.variant_payload.contains_key(v))) => Some(format!("`{n}` (an enum whose variants carry values)")),
            Ty::Named(n) if seen.contains(n) || self.enums.contains_key(n) => None,
            Ty::Named(n) => {
                seen.push(n.clone());
                if self.class_fields.contains_key(n) {
                    Some(format!("`{n}` (a class)"))
                } else if let Some(inner) = self.types.get(n) {
                    self.json_blocker(inner, seen)
                } else if let Some(fs) = self.records.get(n) {
                    fs.iter().find_map(|(_, ft)| self.json_blocker(ft, seen))
                } else {
                    Some(format!("`{n}`"))
                }
            }
            other => Some(format!("`{other}`")),
        }
    }

    /// A `Map` key or `Set` item: integer, text, bool, an enum, a record whose fields are all keys, or an alias of one of those.
    pub(super) fn key_type(&self, t: &Ty) -> bool {
        self.key_type_in(t, &mut vec![])
    }

    fn key_type_in(&self, t: &Ty, seen: &mut Vec<String>) -> bool {
        match t {
            Ty::Int | Ty::Text | Ty::Bool | Ty::Any => true,
            Ty::Named(n) if seen.contains(n) => false,
            Ty::Named(n) => {
                seen.push(n.clone());
                let ok = self.enums.contains_key(n)
                    || self.types.get(n).is_some_and(|inner| self.key_type_in(inner, seen))
                    || self.records.get(n).is_some_and(|fs| !fs.is_empty() && fs.iter().all(|(_, ft)| self.key_type_in(ft, seen)));
                seen.pop();
                ok
            }
            _ => false,
        }
    }

    /// A key that is a record (directly or through an alias): it has no JSON object-key form.
    fn record_key(&self, t: &Ty) -> bool {
        match t {
            Ty::Named(n) => self.records.contains_key(n) || self.types.get(n).is_some_and(|inner| self.record_key(inner)),
            _ => false,
        }
    }

    /// `MapOps.*` and `SetOps.*`: typed from the arguments, since a contract operation cannot be generic.
    /// `OptionOps` and `ResultOps`: the result types come from the argument types (RFC-043).
    fn wrapper_op(&mut self, name: &str, is_opt: bool, op: &str, args: &[Expr], ats: &[Ty], pos: Pos) -> Ty {
        let n = if op == "unwrap_or" { 2 } else { 1 };
        if !self.arity(name, args, n, pos) {
            return Ty::Any;
        }
        let (ok, err) = match (&ats[0], is_opt) {
            (Ty::Opt(t), true) => ((**t).clone(), Ty::Any),
            (Ty::Res(t, e), false) => ((**t).clone(), (**e).clone()),
            (Ty::Any, _) => (Ty::Any, Ty::Any),
            (t, _) => {
                let want = if is_opt { "an Option" } else { "a Result" };
                self.push(self.d("E0201", args[0].pos, format!("`{name}` takes {want}, found {t}")).symbol(name));
                return Ty::Any;
            }
        };
        match op {
            "unwrap_or" => {
                self.want(&ats[1], &ok, args[1].pos);
                join(ok, ats[1].clone())
            }
            "ok" => Ty::Opt(Box::new(ok)),
            "error" => Ty::Opt(Box::new(err)),
            _ => Ty::Bool,
        }
    }

    fn collection_op(&mut self, name: &str, head: &str, op: &str, args: &[Expr], ats: &[Ty], pos: Pos) -> Ty {
        let is_map = head == "MapOps";
        let n = match (is_map, op) {
            (_, "new") => 0,
            (true, "set") => 3,
            (_, "get" | "has" | "remove" | "add" | "union" | "difference") => 2,
            _ => 1,
        };
        if !self.arity(name, args, n, pos) {
            return Ty::Any;
        }
        let kind = if is_map { "Map" } else { "Set" };
        let (k, v) = match ats.first() {
            None => (Ty::Any, Ty::Any),
            Some(Ty::Map(k, v)) if is_map => ((**k).clone(), (**v).clone()),
            Some(Ty::Set(t)) if !is_map => ((**t).clone(), Ty::Any),
            Some(Ty::Any) => (Ty::Any, Ty::Any),
            Some(t) => {
                self.push(self.d("E0201", args[0].pos, format!("`{name}` takes a {kind}, found {t}")).symbol(name));
                return Ty::Any;
            }
        };
        if let Some(item) = ats.get(1).filter(|_| matches!(op, "set" | "get" | "has" | "remove" | "add")) {
            if !self.key_type(item) {
                self.push(self.d("E0201", args[1].pos, format!("a {kind} key must be integer, text, bool, an enum, a record of those or an alias of one, found {item}")).symbol(name));
                return Ty::Any;
            }
            self.want(item, &k, args[1].pos);
        }
        let key = ats.get(1).map_or(k.clone(), |i| join(k.clone(), i.clone()));
        match (is_map, op) {
            (true, "new") => Ty::Map(Box::new(Ty::Any), Box::new(Ty::Any)),
            (true, "set") => {
                self.want(&ats[2], &v, args[2].pos);
                Ty::Map(Box::new(key), Box::new(join(v, ats[2].clone())))
            }
            (true, "get") => Ty::Opt(Box::new(v)),
            (true, "remove") => Ty::Map(Box::new(k), Box::new(v)),
            (true, "keys") => Ty::List(Box::new(k)),
            (true, "values") => Ty::List(Box::new(v)),
            (false, "new") => Ty::Set(Box::new(Ty::Any)),
            (false, "add") => Ty::Set(Box::new(key)),
            (false, "remove") => Ty::Set(Box::new(k)),
            (false, "items") => Ty::List(Box::new(k)),
            (false, "union" | "difference") => {
                self.want(&ats[1], &Ty::Set(Box::new(k.clone())), args[1].pos);
                Ty::Set(Box::new(k))
            }
            (_, "has") => Ty::Bool,
            _ => Ty::Int, // count
        }
    }
}
