use super::*;

impl Ck {
    pub(super) fn expr(&mut self, e: &Expr) -> Ty {
        match &e.kind {
            ExprKind::Unit => Ty::Unit,
            ExprKind::Int { .. } => Ty::Int,
            ExprKind::Dec { .. } => Ty::Dec,
            ExprKind::Str { .. } => Ty::Text,
            ExprKind::Bool { .. } => Ty::Bool,
            ExprKind::Var { name } if name.contains('.') => self.field_path(name, e.pos),
            ExprKind::Var { name } => match self.lookup(name) {
                Some(t) => {
                    self.use_local(name, e.pos);
                    t
                }
                None if name == "None" => Ty::Opt(Box::new(Ty::Any)),
                None if self.variant_payload.contains_key(name) => {
                    self.push(self.d("E0201", e.pos, format!("variant `{name}` carries a value: write `{name}(value)`")));
                    self.use_variant(name, e.pos)
                }
                None if self.variants.contains_key(name) => self.use_variant(name, e.pos),
                None => {
                    self.push(self.d("E0101", e.pos, format!("unknown name `{name}`")).symbol(name));
                    Ty::Any
                }
            },
            ExprKind::Call { callee, args, names, name_pos } => {
                self.arg_names = Some((names.clone(), name_pos.clone()));
                let t = self.call(callee, args, e.pos);
                self.arg_names = None;
                // `Rec(field: v)`: each written name is a use of that field (rename edits it)
                if self.records.contains_key(callee.as_str()) {
                    for (n, at) in names.iter().zip(name_pos) {
                        let owner = self.class_fields.get(callee.as_str()).and_then(|fs| fs.iter().find(|f| f.name == *n)).map_or(callee.as_str(), |f| f.owner.as_str()).to_string();
                        self.use_field(&owner, n, *at);
                    }
                }
                t
            }
            ExprKind::List { items } => {
                let mut elem = Ty::Any;
                for (k, it) in items.iter().enumerate() {
                    let t = self.expr(it);
                    if k == 0 {
                        elem = t;
                    } else {
                        self.want(&t, &elem, it.pos);
                    }
                }
                Ty::List(Box::new(elem))
            }
            ExprKind::Dict { items } => {
                let (mut kt, mut vt, mut mixed) = (Ty::Any, Ty::Any, false);
                for (n, kv) in items.chunks(2).enumerate() {
                    let (k, v) = (self.expr(&kv[0]), self.expr(&kv[1]));
                    if n == 0 {
                        (kt, vt) = (k, v);
                        if !self.key_type(&kt) {
                            self.push(self.d("E0201", kv[0].pos, format!("a dictionary key is integer, text, bool, an enum or an alias of one, found {kt}")).fix("key it by an id or a name"));
                        }
                        continue;
                    }
                    self.want(&k, &kt, kv[0].pos);
                    if !compat(&v, &vt) {
                        mixed = true;
                    }
                }
                if mixed && kt == Ty::Text {
                    vt = Ty::Any; // values of different types: a document for `Json.encode`, not a typed Map
                } else if mixed {
                    self.push(self.d("E0201", e.pos, "the values of a dictionary have different types").fix("values of different types need text keys (a JSON object); or make the values one type"));
                }
                Ty::Map(Box::new(kt), Box::new(vt))
            }
            ExprKind::Update { ty, ty_pos, base, fields } => self.update_expr(ty, *ty_pos, base, fields, e.pos),
            ExprKind::MethodCall { recv, name, name_pos, args, names, arg_name_pos } => {
                self.arg_names = Some((names.clone(), arg_name_pos.clone()));
                self.method_expr(recv, name, *name_pos, args, e.pos)
            }
            ExprKind::Spawn { callee, callee_pos, args, .. } => {
                if self.task_scopes == 0 {
                    self.push(self.d("E0801", e.pos, "`spawn` is only allowed inside a `scope` block").fix("wrap the spawns in `scope { ... }`, which waits for them"));
                }
                self.callee_at = Some(*callee_pos);
                let t = self.call(callee, args, e.pos);
                self.task_boundary(&t, e.pos, "the result");
                Ty::Task(Box::new(t))
            }
            ExprKind::Block { body } => self.block(body),
            ExprKind::Scope { body } => {
                self.task_scopes += 1;
                let t = self.block(body);
                self.task_scopes -= 1;
                t
            }
            ExprKind::With { mode, lock, body } => {
                let t = self.expr(lock);
                let want = if *mode == LockMode::Exclusive { Ty::Mutex } else { Ty::RwLock };
                self.want(&t, &want, lock.pos);
                let read = *mode == LockMode::Read;
                self.read_locks += read as usize;
                let t = self.block(body);
                self.read_locks -= read as usize;
                t
            }
            ExprKind::Binary { op, left, right } => {
                let (l, r) = (self.expr(left), self.expr(right));
                match op {
                    BinOp::Add if l == Ty::Text => {
                        self.want(&r, &Ty::Text, right.pos);
                        Ty::Text
                    }
                    BinOp::Add | BinOp::Sub | BinOp::Mul => {
                        let num = if l == Ty::Dec || r == Ty::Dec { Ty::Dec } else { Ty::Int };
                        self.want(&l, &num, left.pos);
                        self.want(&r, &num, right.pos);
                        num
                    }
                    BinOp::Coalesce => match &l {
                        Ty::Opt(t) => {
                            self.want(&r, t, right.pos);
                            (**t).clone()
                        }
                        Ty::Any => Ty::Any,
                        _ => {
                            self.push(self.d("E0201", left.pos, format!("`??` needs an Option on the left, found {l}")).fix("`a ?? b` unwraps an `Option<T>` with a default `T`; use it only on an Option"));
                            Ty::Any
                        }
                    },
                    BinOp::And | BinOp::Or => {
                        self.want(&l, &Ty::Bool, left.pos);
                        self.want(&r, &Ty::Bool, right.pos);
                        Ty::Bool
                    }
                    BinOp::Eq | BinOp::Ne => {
                        if self.is_instance(&l) || self.is_instance(&r) {
                            self.push(self.d("E0201", right.pos, format!("cannot compare {l} with {r}: instances are references, `==` is not defined for them")).fix("compare the fields you care about, e.g. `a.id == b.id`"));
                        } else if !compat(&l, &r) || l == Ty::Secret || r == Ty::Secret {
                            self.push(self.d("E0201", right.pos, format!("cannot compare {l} with {r}")));
                        }
                        Ty::Bool
                    }
                    _ => {
                        let num = if l == Ty::Dec || r == Ty::Dec { Ty::Dec } else { Ty::Int };
                        self.want(&l, &num, left.pos);
                        self.want(&r, &num, right.pos);
                        Ty::Bool
                    }
                }
            }
            ExprKind::If { cond, then, els } => {
                let c = self.expr(cond);
                self.want(&c, &Ty::Bool, cond.pos);
                let (a, b) = (self.block(then), self.block(els));
                if !compat(&a, &b) {
                    self.push(self.d("E0201", els.pos, format!("branches differ: {a} and {b}")));
                }
                join(a, b)
            }
            ExprKind::Match { scrutinee, arms } => self.match_expr(scrutinee, arms, e.pos),
            ExprKind::Not { operand } => {
                let t = self.expr(operand);
                self.want(&t, &Ty::Bool, operand.pos);
                Ty::Bool
            }
            ExprKind::Field { operand, name, name_pos } => {
                let t = self.expr(operand);
                self.field_of(&t, name, e.pos, *name_pos)
            }
            ExprKind::Neg { operand } => {
                let t = self.expr(operand);
                if !matches!(t, Ty::Int | Ty::Dec | Ty::Any) {
                    self.push(self.d("E0201", operand.pos, format!("cannot negate {t}")));
                    return Ty::Any;
                }
                t
            }
            ExprKind::Try { operand } => {
                let t = self.expr(operand);
                let ret = if let Ctx::Fn { ret, .. } = &self.ctx { Some(ret.clone()) } else { None };
                match t {
                    Ty::Res(ok, err) => {
                        if !matches!(&ret, Some(Ty::Res(_, e2)) if compat(&err, e2)) {
                            self.push(self.d("E0205", e.pos, format!("`?` needs the enclosing fn to return Result<_, {err}>")).fix("convert the error first: `ResultOps.map_err(<expr>, AppErrors.from_text)?`, or match the Err and wrap it by hand"));
                        }
                        *ok
                    }
                    Ty::Any => Ty::Any,
                    other => {
                        self.push(self.d("E0205", e.pos, format!("`?` applies to a Result, found {other}")));
                        Ty::Any
                    }
                }
            }
        }
    }

    /// `invoice.total.amount`: a variable followed by record fields.
    pub(super) fn field_path(&mut self, path: &str, pos: Pos) -> Ty {
        let mut segs = path.split('.');
        let head = segs.next().unwrap_or("");
        let Some(mut t) = self.lookup(head) else {
            self.push(self.d("E0101", pos, format!("unknown name `{head}`")).symbol(head));
            return Ty::Any;
        };
        self.use_local(head, pos);
        let mut col = pos.col + head.chars().count() as u32 + 1;
        for field in segs {
            t = self.field_of(&t, field, pos, Pos { line: pos.line, col });
            col += field.chars().count() as u32 + 1;
        }
        t
    }

    /// The type of `field` on a value of type `t`.
    /// `Order(..o, total: t)` (RFC-047): `o` is an `Order`, each named field exists once and takes its field's type; the result is an `Order`.
    fn update_expr(&mut self, ty: &str, ty_pos: Pos, base: &Expr, fields: &[UpdateField], pos: Pos) -> Ty {
        let bt = self.expr(base);
        let vts: Vec<Ty> = fields.iter().map(|f| self.expr(&f.value)).collect();
        let Some(declared) = self.records.get(ty).cloned().filter(|_| !self.class_fields.contains_key(ty)) else {
            if self.types.contains_key(ty) || self.enums.contains_key(ty) || self.records.contains_key(ty) {
                self.push(self.d("E0201", pos, format!("`{ty}(..x, field: v)` needs a record type; `{ty}` is not one")).fix("a record update copies a `type Name { ... }` value; build anything else with its constructor"));
            } else {
                self.push(self.d("E0101", ty_pos, format!("unknown type `{ty}`")).symbol(ty));
            }
            return Ty::Any;
        };
        let m = self.type_module[ty].clone();
        self.visible(ty, &m, pos);
        self.use_type(ty, ty_pos, "type");
        // a generic record keeps its type arguments: the base fixes them
        let tps = self.generics.get(ty).cloned();
        let mut bound = HashMap::new();
        let result = match &tps {
            Some(ps) => {
                unify(&Ty::Generic(ty.into(), ps.iter().map(|p| Ty::Param(p.clone())).collect()), &bt, &mut bound);
                Ty::Generic(ty.into(), ps.iter().map(|p| bound.get(p).cloned().unwrap_or(Ty::Any)).collect())
            }
            None => Ty::Named(ty.into()),
        };
        self.want(&bt, &result, base.pos);
        let mut seen: Vec<&str> = vec![];
        for (f, vt) in fields.iter().zip(&vts) {
            if seen.contains(&f.name.as_str()) {
                self.push(self.d("E0202", f.pos, format!("field `{}` is given twice in the update of `{ty}`", f.name)));
                continue;
            }
            seen.push(&f.name);
            match declared.iter().find(|(n, _)| *n == f.name) {
                Some((_, ft)) => {
                    self.use_field(ty, &f.name, f.pos);
                    self.want(vt, &subst_if(tps.is_some(), ft, &bound), f.value.pos);
                }
                None => {
                    let names: Vec<&str> = declared.iter().map(|(n, _)| n.as_str()).collect();
                    self.push(self.d("E0101", f.pos, format!("`{ty}` has no field `{}`", f.name)).symbol(&f.name).fix(format!("the fields of `{ty}` are {}", names.join(", "))));
                }
            }
        }
        result
    }

    pub(super) fn field_of(&mut self, t: &Ty, field: &str, pos: Pos, at: Pos) -> Ty {
        match t {
            Ty::Any => Ty::Any,
            Ty::Generic(n, args) if self.records.contains_key(n) => {
                let bound: HashMap<String, Ty> = self.generics.get(n).into_iter().flatten().cloned().zip(args.iter().cloned()).collect();
                match self.records[n].iter().find(|(f, _)| f == field).map(|(_, ft)| subst(ft, &bound)) {
                    Some(ft) => {
                        self.use_field(n, field, at);
                        ft
                    }
                    None => {
                        self.push(self.d("E0101", pos, format!("`{n}` has no field `{field}`")).symbol(field));
                        Ty::Any
                    }
                }
            }
            Ty::Named(n) if self.records.contains_key(n) => match self.records[n].iter().find(|(f, _)| f == field).map(|(_, ft)| ft.clone()) {
                Some(ft) => {
                    self.use_field(n, field, at);
                    if let Some(fi) = self.class_fields.get(n).and_then(|fs| fs.iter().find(|f| f.name == field)).cloned() {
                        self.field_visible(n, &fi, pos);
                    }
                    ft
                }
                None => {
                    self.push(self.d("E0101", pos, format!("`{n}` has no field `{field}`")).symbol(field));
                    Ty::Any
                }
            },
            other => {
                self.push(self.d("E0201", pos, format!("`{other}` has no fields")));
                Ty::Any
            }
        }
    }
}
