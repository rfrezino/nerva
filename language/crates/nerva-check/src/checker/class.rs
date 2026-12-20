//! Classes with fields (RFC-035): instances are shared references, `obj.f = e` changes a field, `obj.f(x)` is
//! `Class.f(obj, x)`. Plain classes (no fields) never reach this code.
use super::*;

impl Ck {
    /// The class whose code is being checked: a function's class, or the target of a `test for`.
    pub(super) fn caller_class(&self) -> Option<String> {
        match &self.ctx {
            Ctx::Fn { class, .. } => Some(class.clone()),
            Ctx::Test { target, .. } => target.clone(),
        }
    }

    pub(super) fn is_instance(&self, t: &Ty) -> bool {
        matches!(t, Ty::Named(n) if self.class_fields.contains_key(n))
    }

    /// E0609 when a field is used outside the class (and that class's tests) that may touch it.
    pub(super) fn field_visible(&mut self, class: &str, f: &FieldInfo, pos: Pos) -> bool {
        if self.may_use(f.visibility, &f.owner) {
            return true;
        }
        let (v, owner) = (f.visibility.keyword(), &f.owner);
        let name = format!("{class}.{}", f.name);
        let who = if f.visibility == Visibility::Protected { format!("`{owner}`, its descendants and their tests") } else { format!("`{owner}` and its tests") };
        self.push(self.d("E0609", pos, format!("field `{name}` is {v}; only {who} may use it")).symbol(&name).fix(format!("make it public by removing `{v}`, or use it from {who}")));
        false
    }

    /// A type that holds a class instance with a field that can change: it cannot cross a task boundary (E0712).
    fn holds_mutable_instance(&self, t: &Ty, seen: &mut Vec<String>) -> bool {
        match t {
            Ty::Opt(x) | Ty::List(x) | Ty::Task(x) | Ty::Set(x) => self.holds_mutable_instance(x, seen),
            Ty::Map(a, b) => self.holds_mutable_instance(a, seen) || self.holds_mutable_instance(b, seen),
            Ty::Res(a, b) => self.holds_mutable_instance(a, seen) || self.holds_mutable_instance(b, seen),
            Ty::Named(n) if !seen.contains(n) => {
                seen.push(n.clone());
                if let Some(fs) = self.class_fields.get(n) {
                    return fs.iter().any(|f| !f.readonly || self.holds_mutable_instance(&f.ty, seen));
                }
                self.records.get(n).is_some_and(|fs| fs.iter().any(|(_, ft)| self.holds_mutable_instance(ft, seen)))
            }
            _ => false,
        }
    }

    pub(super) fn task_boundary(&mut self, t: &Ty, pos: Pos, what: &str) {
        if self.holds_mutable_instance(t, &mut vec![]) {
            self.push(self.d("E0712", pos, format!("{what} of type {t} holds an instance with a field that can change, which tasks cannot share")).fix("make every field `readonly`, pass plain values, or share memory through `State`"));
        }
    }

    /// `Class(a, b)`: arguments for the fields without an initialiser (E0708); a non-public field without one makes
    /// the constructor private to the class and its tests (E0709).
    pub(super) fn construct(&mut self, class: &str, args: &[Expr], ats: &[Ty], pos: Pos) {
        let info = self.class_fields[class].clone();
        let params: Vec<&FieldInfo> = info.iter().filter(|f| !f.init).collect();
        if params.len() != args.len() {
            let list = params.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
            self.push(self.d("E0708", pos, format!("`{class}` is built from ({list}): {} argument(s), found {}", params.len(), args.len())).symbol(class).fix("pass one value per field without an initialiser, in declaration order"));
        } else {
            for ((a, t), f) in args.iter().zip(ats).zip(&params) {
                if !compat(t, &f.ty) {
                    self.push(self.d("E0708", a.pos, format!("`{class}` field `{}` is {}, found {t}", f.name, f.ty)).symbol(class));
                }
            }
        }
        if let Some(f) = params.iter().find(|f| !f.visibility.is_public()) {
            if !self.caller_class().is_some_and(|c| self.within(&c, class)) {
                let v = f.visibility.keyword();
                self.push(self.d("E0709", pos, format!("`{class}` has a {v} field `{}` without an initialiser, so only `{class}`, its descendants and their tests can construct it", f.name)).symbol(class).fix(format!("add a public factory function to `{class}` (e.g. `fn create(...) -> {class}`) and call that, or give `{}` an initialiser", f.name)));
            }
        }
    }

    /// `recv.f(args)` where `recv` is a local path holding a class instance: `Class.f(recv, args)`.
    pub(super) fn method_call(&mut self, recv: &str, f: &str, args: &[Expr], ats: &[Ty], pos: Pos, at: Pos, kind: &'static str) -> Option<Ty> {
        let head = recv.split('.').next().unwrap_or(recv);
        self.lookup(head)?;
        let rt = self.field_path(recv, pos);
        let Ty::Named(class) = &rt else { return None };
        if !self.class_fields.contains_key(class) {
            return None;
        }
        let f_at = Pos { line: at.line, col: at.col + recv.chars().count() as u32 + 1 };
        Some(self.method_on(&rt, f, args, ats, pos, f_at, kind))
    }

    /// `Class.f(recv, args)` for a receiver of static type `rt`: the nearest definition up the `extends` chain.
    pub(super) fn method_on(&mut self, rt: &Ty, f: &str, args: &[Expr], ats: &[Ty], pos: Pos, f_at: Pos, kind: &'static str) -> Ty {
        let Ty::Named(class) = rt else { return Ty::Any };
        let Some(full) = self.lookup_fn_in_chain(class, f) else {
            self.push(self.d("E0101", pos, format!("`{class}` has no function `{f}`")).symbol(format!("{class}.{f}")));
            return Ty::Any;
        };
        let sig = self.fns[&full].clone();
        let an = self.arg_names.take();
        self.use_arg_names(&full, an);
        if !sig.params.first().is_some_and(|p| compat(rt, p)) {
            self.push(self.d("E0101", pos, format!("`{full}` does not take `self`, so it is not called on an instance")).symbol(&full).fix(format!("call it as `{full}(...)`, or add `self` as its first parameter")));
            return Ty::Any;
        }
        let s = self.site(f_at, f.chars().count() as u32, kind);
        self.refs.add(format!("fn:{full}"), s);
        let before = self.diags.len();
        self.visible(&full, &sig.module, pos);
        if self.diags.len() == before {
            self.private_check(&full, &sig, pos);
        }
        for cap in &sig.needs {
            self.need(cap, &full, pos);
        }
        if self.arity(&full, args, sig.params.len() - 1, pos) {
            for ((a, t), p) in args.iter().zip(ats).zip(&sig.params[1..]) {
                self.want(t, p, a.pos);
            }
        }
        sig.ret
    }

    /// `expr.f(args)` (a receiver that is not a plain path, as in `c.add(3).value()`).
    pub(super) fn method_expr(&mut self, recv: &Expr, f: &str, f_at: Pos, args: &[Expr], pos: Pos) -> Ty {
        let an = self.arg_names.take();
        let rt = self.expr(recv);
        let ats: Vec<Ty> = args.iter().map(|a| self.expr(a)).collect();
        self.arg_names = an;
        match &rt {
            Ty::Any => Ty::Any,
            Ty::Named(c) if self.class_fields.contains_key(c) => self.method_on(&rt, f, args, &ats, pos, f_at, "call"),
            other => {
                self.push(self.d("E0101", pos, format!("`{other}` has no function `{f}`: only class instances have functions called with `.`")).symbol(f).fix(format!("Nerva has no methods on values; call a plain function or a std contract op, e.g. `OptionOps.unwrap_or(x, d)` instead of `x.unwrap_or(d)`")));
                Ty::Any
            }
        }
    }

    /// `obj.field = e`: the receiver is an instance, the field is visible, not `readonly`, and the value fits.
    pub(super) fn assign(&mut self, target: &Expr, value: &Expr) {
        let vt = self.expr(value);
        if let ExprKind::Var { name } = &target.kind {
            if !name.contains('.') {
                return self.assign_local(name, target.pos, &vt, value.pos);
            }
        }
        let (rt, field, at) = match &target.kind {
            ExprKind::Var { name } if name.contains('.') => {
                let (recv, f) = name.rsplit_once('.').unwrap_or((name, ""));
                let at = Pos { line: target.pos.line, col: target.pos.col + recv.chars().count() as u32 + 1 };
                (self.field_path(recv, target.pos), f.to_string(), at)
            }
            ExprKind::Field { operand, name, name_pos } => (self.expr(operand), name.clone(), *name_pos),
            _ => return,
        };
        let Ty::Named(class) = &rt else {
            if rt != Ty::Any {
                self.push(self.d("E0711", target.pos, format!("`{field}` is a field of {rt}, which is not a class instance")).fix("only fields of class instances can be assigned; build a new value with `let`"));
            }
            return;
        };
        let Some(info) = self.class_fields.get(class).cloned() else {
            if self.records.contains_key(class) {
                self.push(self.d("E0711", target.pos, format!("`{class}` is a record, a value: its fields cannot be assigned")).fix(format!("build a changed copy: `{class}(...)` with the new value, or make `{class}` a class with fields")));
            }
            return;
        };
        let Some(f) = info.iter().find(|f| f.name == field) else {
            self.push(self.d("E0101", target.pos, format!("`{class}` has no field `{field}`")).symbol(&field));
            return;
        };
        let s = self.site(at, field.chars().count() as u32, "assign");
        self.refs.add(format!("field:{class}.{field}"), s);
        if !self.field_visible(class, f, target.pos) {
            return;
        }
        if f.readonly {
            self.push(self.d("E0710", target.pos, format!("field `{class}.{field}` is readonly")).symbol(format!("{class}.{field}")).fix(format!("remove `readonly` from the field, or build a new {class}")));
            return;
        }
        self.want(&vt, &f.ty, value.pos);
    }

    /// `name = value` for a local: it must be a `var`, and the value must fit its type (RFC-056).
    fn assign_local(&mut self, name: &str, at: Pos, vt: &Ty, vpos: Pos) {
        let Some(t) = self.lookup(name) else {
            self.push(self.d("E0101", at, format!("`{name}` is not declared")).symbol(name).fix(format!("declare it first with `var {name} = ...`")));
            return;
        };
        if !self.is_mut(name) {
            self.push(self.d("E0711", at, format!("`{name}` is not a `var`: a `let` or a parameter cannot be assigned")).fix(format!("declare it with `var {name} = ...`, or bind a new name with `let`")));
            return;
        }
        self.want(vt, &t, vpos);
    }

    /// Initialisers of a class's fields: typed against the field, with no `self` and no other field in scope.
    pub(super) fn check_class_inits(&mut self, r: &RecordDecl) {
        let Some(decls) = &r.class else { return };
        self.in_fn = r.name.clone();
        for d in decls {
            let Some(init) = &d.init else { continue };
            struct Names(Vec<String>);
            impl Visit for Names {
                fn expr(&mut self, e: &Expr) {
                    if let ExprKind::Var { name } = &e.kind {
                        self.0.push(name.split('.').next().unwrap_or(name).to_string());
                    }
                }
            }
            let mut used = Names(vec![]);
            walk_expr(&mut used, init);
            if let Some(n) = used.0.iter().find(|n| *n == "self" || decls.iter().any(|f| f.name == **n)) {
                self.push(self.d("E0707", init.pos, format!("the initialiser of `{}` uses `{n}`; an initialiser sees neither `self` nor other fields", d.name)).fix("use a literal or a call that does not depend on the instance, or take the value as a constructor argument"));
                continue;
            }
            self.ctx = Ctx::Fn { name: format!("{}.{}", r.name, d.name), class: r.name.clone(), needs: vec![], ret: Ty::Unit };
            self.scopes = vec![HashMap::new()];
            let t = self.expr(init);
            let want = self.class_fields.get(&r.name).and_then(|fs| fs.iter().find(|f| f.name == d.name)).map(|f| f.ty.clone());
            if let Some(w) = want.filter(|w| !compat(&t, w)) {
                self.push(self.d("E0707", init.pos, format!("the initialiser of `{}` is {t}, the field is {w}", d.name)));
            }
        }
    }
}

/// Inheritance (RFC-035 phase 3): `extends`, `override`, subtyping and the protected wall.
impl Ck {
    /// `anc` is `class` or one of its ancestors.
    pub(super) fn within(&self, class: &str, anc: &str) -> bool {
        class == anc || is_subclass(class, anc)
    }

    /// The nearest definition of `f` at `class` or above: `Owner.f`.
    pub(super) fn lookup_fn_in_chain(&self, class: &str, f: &str) -> Option<String> {
        let mut cur = Some(class.to_string());
        for _ in 0..=self.parents.len() {
            let c = cur?;
            let full = format!("{c}.{f}");
            if self.fns.contains_key(&full) {
                return Some(full);
            }
            cur = self.parents.get(&c).cloned();
        }
        None
    }

    /// `Child.f` where `f` is defined by an ancestor: the full name of that definition.
    pub(super) fn inherited_name(&self, name: &str) -> Option<String> {
        if self.fns.contains_key(name) || builtin(name).is_some() {
            return None;
        }
        let (class, f) = name.split_once('.')?;
        let parent = self.parents.get(class)?;
        self.lookup_fn_in_chain(parent, f)
    }

    /// Whether code in the current class (or the `test for` target) may use something of `owner` with this visibility.
    pub(super) fn may_use(&self, v: Visibility, owner: &str) -> bool {
        match (v, self.caller_class()) {
            (Visibility::Public, _) => true,
            (Visibility::Protected, Some(c)) => self.within(&c, owner),
            (Visibility::Private, Some(c)) => c == owner,
            _ => false,
        }
    }

    /// Parents, field lists with inherited fields first, and the member rules E0704 to E0706.
    pub(super) fn declare_hierarchy(&mut self, p: &Program) {
        let records: Vec<(&RecordDecl, String, String)> = p
            .files
            .iter()
            .flat_map(|f| f.items.iter().map(move |i| (f, i)))
            .filter_map(|(f, i)| if let Item::Record(r) = i { Some((r, f.name.clone(), module_of(&f.name))) } else { None })
            .filter(|(r, ..)| r.class.is_some())
            .collect();
        for (r, file, module) in &records {
            let Some(parent) = &r.extends else { continue };
            if let Some(f) = p.files.iter().find(|f| &f.name == file) {
                self.set_file(f);
            }
            self.module = module.clone();
            let at = r.extends_pos.unwrap_or(r.pos);
            let problem = if self.impls.contains_key(parent) {
                Some(format!("`{parent}` satisfies a contract, so it is final"))
            } else if self.impls.contains_key(&r.name) {
                Some(format!("`{}` satisfies a contract, so it cannot extend a class", r.name))
            } else if self.class_fields.contains_key(parent) {
                None
            } else if self.records.contains_key(parent) {
                Some(format!("`{parent}` is a record, not a class"))
            } else if self.contracts.contains_key(parent) {
                Some(format!("`{parent}` is a contract, not a class"))
            } else {
                Some(format!("unknown class `{parent}`"))
            };
            match problem {
                Some(m) => self.push(self.d("E0704", at, m).symbol(parent).fix("extend a plain class declared in an imported module")),
                None => {
                    let m = self.type_module[parent].clone();
                    self.visible(parent, &m, at);
                    self.use_type(parent, at, "extends");
                    self.parents.insert(r.name.clone(), parent.clone());
                }
            }
        }
        // a cycle is cut at every class on it, so every walk below ends
        let cyclic: Vec<String> = self
            .parents
            .keys()
            .filter(|c| {
                let (mut cur, mut n) = (c.as_str(), 0);
                while let Some(next) = self.parents.get(cur) {
                    cur = next;
                    n += 1;
                    if cur == c.as_str() || n > self.parents.len() {
                        return true;
                    }
                }
                false
            })
            .cloned()
            .collect();
        for c in &cyclic {
            if let Some((r, file, _)) = records.iter().find(|(r, ..)| &r.name == c) {
                self.file = file.clone();
                self.push(self.d("E0704", r.pos, format!("`{c}` extends itself through its ancestors")).symbol(c).fix("break the cycle: a class has one parent and no descendant can be its ancestor"));
            }
            self.parents.remove(c);
        }
        set_parents(self.parents.clone());
        // fields: ancestors first
        let own: HashMap<String, Vec<FieldInfo>> = self.class_fields.clone();
        for (r, file, _) in &records {
            let mut chain = vec![r.name.clone()];
            while let Some(p) = self.parents.get(chain.last().unwrap()) {
                chain.push(p.clone());
            }
            chain.reverse();
            let mut all: Vec<FieldInfo> = vec![];
            for c in &chain {
                for f in own.get(c).into_iter().flatten() {
                    if c == &r.name && all.iter().any(|a| a.name == f.name) {
                        self.file = file.clone();
                        let pos = r.class.iter().flatten().find(|d| d.name == f.name).map_or(r.pos, |d| d.pos);
                        self.push(self.d("E0707", pos, format!("field `{}` is already declared by an ancestor of `{}`", f.name, r.name)).symbol(&f.name).fix("rename the field; an inherited field cannot be redeclared"));
                        continue;
                    }
                    all.push(f.clone());
                }
            }
            let ty = all.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
            self.records.insert(r.name.clone(), ty);
            self.class_fields.insert(r.name.clone(), all);
        }
        self.check_overrides(p);
    }

    /// E0705 (replacing an inherited function without `override`) and E0706 (an `override` that overrides nothing valid).
    fn check_overrides(&mut self, p: &Program) {
        for f in &p.files {
            self.set_file(f);
            for item in &f.items {
                let Item::Fn(d) = item else { continue };
                let Some((class, name)) = d.name.split_once('.') else { continue };
                let Some(parent) = self.parents.get(class).cloned() else {
                    if d.is_override {
                        self.push(self.d("E0706", d.pos, format!("`override` on `{}`, but `{class}` has no parent", d.name)).symbol(&d.name).fix("remove `override`, or make the class extend the class that defines it"));
                    }
                    continue;
                };
                let anc = self.lookup_fn_in_chain(&parent, name);
                let anc_sig = anc.as_ref().and_then(|a| self.fns.get(a)).cloned();
                if !d.is_override {
                    if let (Some(a), Some(s)) = (&anc, &anc_sig) {
                        if !matches!(s.visibility, Visibility::Private) {
                            self.push(self.d("E0705", d.pos, format!("`{}` replaces the inherited `{a}`", d.name)).symbol(&d.name).fix("write `override` before `fn`, or rename the function"));
                        }
                    }
                    continue;
                }
                let bad = |ck: &mut Self, why: String| ck.push(ck.d("E0706", d.pos, why).symbol(&d.name).fix("override an inherited public or protected instance function with the same signature, or remove `override`"));
                if !self.fn_instance.contains(&d.name) {
                    bad(self, format!("`override` needs an instance function (first parameter `self`); `{}` has none", d.name));
                    continue;
                }
                let (Some(a), Some(s)) = (anc, anc_sig) else {
                    bad(self, format!("`{}` overrides nothing: no ancestor of `{class}` defines `{name}`", d.name));
                    continue;
                };
                let Some(mine) = self.fns.get(&d.name).cloned() else { continue };
                if s.visibility == Visibility::Private {
                    bad(self, format!("`{a}` is private to its class, so it cannot be overridden"));
                } else if !self.fn_instance.contains(&a) {
                    bad(self, format!("`{a}` is not an instance function, so it cannot be overridden"));
                } else if mine.params[1..] != s.params[1..] || mine.ret != s.ret || mine.visibility != s.visibility {
                    bad(self, format!("`{}` must keep the parameters, return type and visibility of `{a}`", d.name));
                } else if let Some(extra) = mine.needs.iter().find(|n| !s.needs.contains(n)) {
                    bad(self, format!("`{}` needs {extra}, which `{a}` does not declare; an override may need less, never more", d.name));
                } else {
                    // the root of the family: the farthest ancestor that defines `name`
                    let mut root = a.clone();
                    let mut cur = self.parents.get(a.split('.').next().unwrap_or("")).cloned();
                    while let Some(c) = cur {
                        if self.fns.contains_key(&format!("{c}.{name}")) {
                            root = format!("{c}.{name}");
                        }
                        cur = self.parents.get(&c).cloned();
                    }
                    self.refs.overrides.insert(format!("fn:{}", d.name), format!("fn:{root}"));
                    let at = self.site(d.pos, name.chars().count() as u32, "override");
                    self.refs.add(format!("fn:{root}"), at);
                }
            }
        }
    }
}
