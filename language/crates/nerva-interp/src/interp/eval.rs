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

    /// Argument values of a call. For `map|filter|all|any` the second argument is a function name, passed as text unevaluated.
    fn eval_call_args(&mut self, callee: &str, args: &[Expr]) -> Result<Vec<Value>, Ctl> {
        let fn_arg = FN_ARG_BUILTINS.contains(&callee) && !self.fns.contains_key(callee);
        args.iter()
            .enumerate()
            .map(|(i, a)| match (&a.kind, fn_arg && i == 1) {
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
            ExprKind::Call { callee, args } => {
                let vs = self.eval_call_args(callee, args)?;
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
            ExprKind::Var { name } if name.contains('.') => {
                let mut segs = name.split('.');
                let head = segs.next().unwrap_or("");
                let mut v = self.env.iter().rev().find_map(|s| s.get(head).cloned()).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("unbound `{name}`")))?;
                for field in segs {
                    v = match v {
                        Value::Rec(_, fs) => fs.into_iter().find(|(f, _)| f == field).map(|(_, x)| x).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("no field `{field}`")))?,
                        _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("`{field}` on a non-record"))),
                    };
                }
                Ok(v)
            }
            ExprKind::Int { value } => Ok(Value::Int(*value)),
            ExprKind::Str { value } => Ok(Value::Str(value.clone())),
            ExprKind::Bool { value } => Ok(Value::Bool(*value)),
            ExprKind::Var { name } if name == "None" => Ok(Value::NoneV),
            ExprKind::Var { name } => self.env.iter().rev().find_map(|s| s.get(name).cloned()).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("unbound `{name}`"))),
            ExprKind::Call { callee, args } => {
                let vs = self.eval_call_args(callee, args)?;
                let r = self.call(callee, vs);
                if let Ok(Value::ErrV(p)) = &r {
                    self.note_err(callee, e.pos, p);
                }
                r
            }
            ExprKind::Spawn { callee, args, .. } => {
                let vs = args.iter().map(|a| self.eval(a)).collect::<Result<Vec<_>, _>>()?;
                self.spawn(callee, vs)
            }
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
            ExprKind::Field { operand, name, .. } => match self.eval(operand)? {
                Value::Rec(_, fs) => fs.into_iter().find(|(f, _)| f == name).map(|(_, x)| x).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("no field `{name}`"))),
                _ => Err(Ctl::Fail(ErrorKind::Internal, format!("`{name}` on a non-record"))),
            },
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
