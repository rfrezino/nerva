use super::*;

impl<'a> Interp<'a> {
    /// The first arm matching `v`, with its bindings pushed as a scope the caller must pop.
    fn select_arm<'e>(&mut self, arms: &'e [Arm], v: &Value) -> Result<&'e Arm, Ctl> {
        for arm in arms {
            let mut bound = vec![];
            if pat_match(&arm.pat, v, &mut bound) {
                self.env.push(bound.into_iter().collect());
                self.hit(arm);
                return Ok(arm);
            }
        }
        Err(Ctl::Fail(ErrorKind::NoMatch, "no match arm matched".into()))
    }

    /// The callee and argument values of a call. `obj.f(x)` on a class instance is `Class.f(obj, x)` (RFC-035 D2.4):
    /// a local named like the head wins over a class or contract, as it does for field reads.
    fn prepare_call(&mut self, callee: &str, args: &[Expr]) -> Result<(String, Vec<Value>), Ctl> {
        if let Some((recv, f)) = callee.rsplit_once('.').filter(|_| !self.fns.contains_key(callee)) {
            let head = recv.split('.').next().unwrap_or(recv);
            if self.env.iter().rev().any(|s| s.contains_key(head)) {
                if let Value::Obj(o) = self.path_value(recv)? {
                    let mut vs = vec![Value::Obj(o.clone())];
                    for a in args {
                        vs.push(self.eval(a)?);
                    }
                    return Ok((format!("{}.{f}", o.0.class), vs));
                }
            }
        }
        Ok((callee.to_string(), self.eval_call_args(callee, args)?))
    }

    /// The value of `a.b.c`: a local, then fields.
    fn path_value(&self, path: &str) -> R {
        let mut segs = path.split('.');
        let head = segs.next().unwrap_or("");
        let mut v = self.env.iter().rev().find_map(|s| s.get(head).cloned()).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("unbound `{path}`")))?;
        for field in segs {
            v = field_value(v, field)?;
        }
        Ok(v)
    }

    /// `obj.field = value`.
    pub(super) fn assign(&mut self, target: &Expr, value: Value) -> Result<(), Ctl> {
        if let ExprKind::Var { name } = &target.kind {
            if !name.contains('.') {
                // a `var` local: replace it in the innermost frame that holds it
                return match self.env.iter_mut().rev().find_map(|f| f.get_mut(name)) {
                    Some(slot) => {
                        *slot = value;
                        Ok(())
                    }
                    None => Err(Ctl::Fail(ErrorKind::Internal, format!("cannot assign `{name}`"))),
                };
            }
        }
        let (recv, field) = match &target.kind {
            ExprKind::Var { name } => {
                let (r, f) = name.rsplit_once('.').ok_or_else(|| Ctl::Fail(ErrorKind::Internal, "assignment needs a field".into()))?;
                (self.path_value(r)?, f.to_string())
            }
            ExprKind::Field { operand, name, .. } => (self.eval(operand)?, name.clone()),
            _ => return Err(Ctl::Fail(ErrorKind::Internal, "assignment needs a field".into())),
        };
        match recv {
            Value::Obj(o) if o.set(&field, value) => Ok(()),
            _ => Err(Ctl::Fail(ErrorKind::Internal, format!("cannot assign `{field}`"))),
        }
    }

    /// Argument values of a call. For `map|filter|all|any|fold` the function-name argument is passed as text unevaluated.
    fn eval_call_args(&mut self, callee: &str, args: &[Expr]) -> Result<Vec<Value>, Ctl> {
        let fn_arg = if self.fns.contains_key(callee) { None } else { fn_arg_index(callee).or_else(|| handler_arg_index(callee, args.len())).or_else(|| type_arg_index(callee)) };
        args.iter()
            .enumerate()
            .map(|(i, a)| match (&a.kind, fn_arg == Some(i)) {
                (ExprKind::Var { name }, true) => Ok(Value::Str(name.clone())),
                _ => self.eval(a),
            })
            .collect()
    }

    /// `eval` for an expression in tail position: a call to a user function becomes `Ctl::Tail`.
    pub(super) fn eval_tail(&mut self, e: &Expr) -> R {
        match &e.kind {
            ExprKind::If { cond, then, els } => {
                let b = if self.eval(cond)? == Value::Bool(true) { then } else { els };
                self.hit(b);
                self.block_tail(b)
            }
            ExprKind::Match { scrutinee, arms } => {
                let v = self.eval(scrutinee)?;
                let arm = self.select_arm(arms, &v)?;
                let r = self.eval_tail(&arm.body);
                self.env.pop();
                r
            }
            ExprKind::Call { callee, args, .. } => {
                let (callee, vs) = self.prepare_call(callee, args)?;
                let callee = &callee;
                let r = self.call_tail(callee, vs);
                if let Ok(Value::ErrV(p)) = &r {
                    self.note_err(callee, e.pos, p);
                }
                r
            }
            _ => self.eval(e),
        }
    }

    pub(super) fn eval(&mut self, e: &Expr) -> R {
        match &e.kind {
            ExprKind::Unit => Ok(Value::Unit),
            ExprKind::Dec { value } => {
                let (whole, frac) = value.split_once('.').unwrap_or((value, ""));
                let m: i128 = format!("{whole}{frac}").parse().map_err(|_| Ctl::Fail(ErrorKind::Internal, "decimal literal too large".into()))?;
                Ok(dec_norm(m, frac.len() as u32))
            }
            ExprKind::Var { name } if name.contains('.') => self.path_value(name),
            ExprKind::Int { value } => Ok(Value::Int(*value)),
            ExprKind::Str { value } => Ok(Value::Str(value.clone())),
            ExprKind::Bool { value } => Ok(Value::Bool(*value)),
            ExprKind::Var { name } if name == "None" => Ok(Value::NoneV),
            ExprKind::Var { name } => match self.env.iter().rev().find_map(|s| s.get(name).cloned()) {
                Some(v) => Ok(v),
                None if self.variants.contains(name.as_str()) => Ok(Value::Rec(name.clone(), vec![])),
                None => Err(Ctl::Fail(ErrorKind::Internal, format!("unbound `{name}`"))),
            },
            ExprKind::Call { callee, args, .. } => {
                let (callee, vs) = self.prepare_call(callee, args)?;
                let callee = &callee;
                let r = self.call(callee, vs);
                if let Ok(Value::ErrV(p)) = &r {
                    self.note_err(callee, e.pos, p);
                }
                r
            }
            ExprKind::List { items } => {
                let mut vs = Vec::with_capacity(items.len());
                for it in items {
                    vs.push(self.eval(it)?);
                }
                Ok(Value::list(vs))
            }
            ExprKind::Dict { items } => {
                let mut m = im::OrdMap::new();
                for kv in items.chunks(2) {
                    let k = self.eval(&kv[0])?;
                    let v = self.eval(&kv[1])?;
                    let key = Key::of(&k).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, "a dictionary key is an integer, text, bool, a record of those or an enum variant".into()))?;
                    m.insert(key, v);
                }
                Ok(Value::Map(m))
            }
            ExprKind::Update { base, fields, .. } => {
                let Value::Rec(n, mut fs) = self.eval(base)? else { return Err(Ctl::Fail(ErrorKind::Internal, "a record update on a non-record".into())) };
                for f in fields {
                    let v = self.eval(&f.value)?;
                    match fs.iter_mut().find(|(k, _)| *k == f.name) {
                        Some(slot) => slot.1 = v,
                        None => return Err(Ctl::Fail(ErrorKind::Internal, format!("no field `{}`", f.name))),
                    }
                }
                Ok(Value::Rec(n, fs))
            }
            ExprKind::MethodCall { recv, name, args, .. } => {
                let Value::Obj(o) = self.eval(recv)? else { return Err(Ctl::Fail(ErrorKind::Internal, format!("`.{name}(...)` on a non-instance"))) };
                let mut vs = vec![Value::Obj(o.clone())];
                for a in args {
                    vs.push(self.eval(a)?);
                }
                let callee = format!("{}.{name}", o.0.class);
                let r = self.call(&callee, vs);
                if let Ok(Value::ErrV(p)) = &r {
                    self.note_err(&callee, e.pos, p);
                }
                r
            }
            ExprKind::Spawn { callee, args, .. } => {
                let vs = args.iter().map(|a| self.eval(a)).collect::<Result<Vec<_>, _>>()?;
                self.spawn(callee, vs)
            }
            ExprKind::Block { body } => self.block(body),
            ExprKind::Scope { body } => {
                self.scopes.push(vec![]);
                let r = self.block(body);
                // the scope ends only when every task started in it has finished
                let tasks = self.scopes.pop().unwrap_or_default();
                let mut failure = None;
                for t in tasks {
                    if let Err(Ctl::Fail(_, m)) = join_task_if_running(&t) {
                        failure.get_or_insert(m);
                    }
                }
                match (r, failure) {
                    (Err(e), _) => Err(e),
                    (Ok(_), Some(m)) => Err(Ctl::Fail(ErrorKind::Task, format!("a task failed: {m}"))),
                    (Ok(v), None) => Ok(v),
                }
            }
            ExprKind::With { mode, lock, body } => {
                // the guard is held for the whole block and dropped on every way out, including `?`
                match (self.eval(lock)?, mode) {
                    (Value::Lock(l), LockMode::Exclusive) => {
                        let _guard = l.0.lock().unwrap_or_else(|e| e.into_inner());
                        self.block(body)
                    }
                    (Value::RwLock(l), LockMode::Read) => {
                        let _guard = l.0.read().unwrap_or_else(|e| e.into_inner());
                        self.block(body)
                    }
                    (Value::RwLock(l), LockMode::Write) => {
                        let _guard = l.0.write().unwrap_or_else(|e| e.into_inner());
                        self.block(body)
                    }
                    _ => Err(Ctl::Fail(ErrorKind::Internal, "`with` needs a Mutex, or a RwLock with `read` or `write`".into())),
                }
            }
            ExprKind::Binary { op: BinOp::Coalesce, left, right } => match self.eval(left)? {
                Value::SomeV(x) => Ok(*x),
                _ => self.eval(right),
            },
            ExprKind::Binary { op: op @ (BinOp::And | BinOp::Or), left, right } => {
                // short-circuit: the right side runs only when the left does not decide the result
                let l = self.eval(left)? == Value::Bool(true);
                if (*op == BinOp::And) == l { self.eval(right) } else { Ok(Value::Bool(l)) }
            }
            ExprKind::Binary { op, left, right } => {
                let (l, r) = (self.eval(left)?, self.eval(right)?);
                binary(*op, l, r)
            }
            ExprKind::Not { operand } => Ok(Value::Bool(self.eval(operand)? != Value::Bool(true))),
            ExprKind::Field { operand, name, .. } => field_value(self.eval(operand)?, name),
            ExprKind::If { cond, then, els } => {
                let b = if self.eval(cond)? == Value::Bool(true) { then } else { els };
                self.hit(b);
                self.block(b)
            }
            ExprKind::Match { scrutinee, arms } => {
                let v = self.eval(scrutinee)?;
                let arm = self.select_arm(arms, &v)?;
                let r = self.eval(&arm.body);
                self.env.pop();
                r
            }
            ExprKind::Neg { operand } => match self.eval(operand)? {
                Value::Int(n) => n.checked_neg().map(Value::Int).ok_or_else(|| Ctl::Fail(ErrorKind::Overflow, "integer overflow".into())),
                Value::Dec(m, s) => Ok(Value::Dec(-m, s)),
                _ => Err(Ctl::Fail(ErrorKind::Internal, "cannot negate".into())),
            },
            ExprKind::Try { operand } => match self.eval(operand)? {
                Value::OkV(v) => Ok(*v),
                Value::ErrV(p) => {
                    self.hop(&p, e.pos);
                    Err(Ctl::Ret(Value::ErrV(p)))
                }
                _ => Err(Ctl::Fail(ErrorKind::Internal, "`?` on a non-Result".into())),
            },
        }
    }
}

/// A field of a record (a copy) or of a class instance (the current slot).
fn field_value(v: Value, field: &str) -> R {
    match v {
        Value::Rec(_, fs) => fs.into_iter().find(|(f, _)| f == field).map(|(_, x)| x).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("no field `{field}`"))),
        Value::Obj(o) => o.get(field).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("no field `{field}`"))),
        _ => Err(Ctl::Fail(ErrorKind::Internal, format!("`{field}` on a non-record"))),
    }
}
