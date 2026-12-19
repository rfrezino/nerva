use super::*;

impl Printer {
    /// The expression on one line, or None when it needs several (match, or an `if` with real blocks).
    pub(super) fn inline(&self, e: &Expr, min: u8) -> Option<String> {
        let s = match &e.kind {
            ExprKind::Unit => "()".to_string(),
            ExprKind::Int { value } => value.to_string(),
            ExprKind::Dec { value } => value.clone(),
            ExprKind::Str { value } => quote(value),
            ExprKind::Bool { value } => value.to_string(),
            ExprKind::Var { name } => self.callee_text(name, &[]),
            ExprKind::Call { callee, args, names, .. } => {
                let a: Option<Vec<String>> = args.iter().enumerate().map(|(k, a)| self.inline(a, 0).map(|v| named(names, k, v))).collect();
                format!("{}({})", self.callee_text(callee, args), a?.join(", "))
            }
            ExprKind::List { items } => {
                let a: Option<Vec<String>> = items.iter().map(|a| self.inline(a, 0)).collect();
                format!("[{}]", a?.join(", "))
            }
            ExprKind::Dict { items } => {
                let a: Option<Vec<String>> = items.chunks(2).map(|kv| Some(format!("{}: {}", self.inline(&kv[0], 0)?, self.inline(&kv[1], 0)?))).collect();
                format!("{{{}}}", a?.join(", "))
            }
            ExprKind::Update { ty, base, fields, .. } => {
                let f: Option<Vec<String>> = fields.iter().map(|f| self.inline(&f.value, 0).map(|v| format!(", {}: {v}", f.name))).collect();
                format!("{ty}(..{}{})", self.inline(base, 0)?, f?.concat())
            }
            ExprKind::MethodCall { recv, name, args, names, .. } => {
                let a: Option<Vec<String>> = args.iter().enumerate().map(|(k, a)| self.inline(a, 0).map(|v| named(names, k, v))).collect();
                format!("{}.{name}({})", self.inline(recv, 8)?, a?.join(", "))
            }
            ExprKind::Binary { op, left, right } => {
                let p = prec(e);
                let (lm, rm) = if p == 3 { (4, 4) } else if p == 0 { (1, 0) } else { (p, p + 1) };
                format!("{} {} {}", self.inline(left, lm)?, op_str(*op), self.inline(right, rm)?)
            }
            ExprKind::Neg { operand } => format!("-{}", self.inline(operand, 7)?),
            ExprKind::Not { operand } => format!("!{}", self.inline(operand, 7)?),
            ExprKind::Field { operand, name, .. } => format!("{}.{name}", self.inline(operand, 8)?),
            ExprKind::Try { operand } => format!("{}?", self.inline(operand, 8)?),
            ExprKind::If { cond, then, els } => {
                if self.comments_within(then) || self.comments_within(els) {
                    return None;
                }
                let one = |b: &Block| if b.stmts.is_empty() { b.tail.as_ref().and_then(|t| self.inline(t, 0)) } else { None };
                match else_if(els) {
                    Some(next) => format!("if {} {{ {} }} else {}", self.inline(cond, 0)?, one(then)?, self.inline(next, 0)?),
                    None => format!("if {} {{ {} }} else {{ {} }}", self.inline(cond, 0)?, one(then)?, one(els)?),
                }
            }
            ExprKind::Spawn { callee, args, names, .. } => {
                let a: Option<Vec<String>> = args.iter().enumerate().map(|(k, a)| self.inline(a, 0).map(|v| named(names, k, v))).collect();
                format!("spawn {}({})", self.callee_text(callee, args), a?.join(", "))
            }
            ExprKind::Match { .. } | ExprKind::Scope { .. } | ExprKind::With { .. } | ExprKind::Block { .. } => return None,
        };
        Some(if prec(e) < min { format!("({s})") } else { s })
    }

    pub(super) fn expr(&mut self, e: &Expr, min: u8, ind: usize) {
        if let Some(s) = self.inline(e, min) {
            if self.col() + s.len() <= WIDTH {
                self.out.push_str(&s);
                return;
            }
        }
        // too long but printable on one line: break it after the `(` or `[`, one argument per line
        self.wrap = self.inline(e, min).is_some() && matches!(e.kind, ExprKind::Call { .. } | ExprKind::MethodCall { .. } | ExprKind::Spawn { .. } | ExprKind::List { .. });
        let paren = prec(e) < min;
        if paren {
            self.out.push('(');
        }
        match &e.kind {
            ExprKind::Call { callee, args, names, .. } => {
                self.out.push_str(&format!("{}(", self.callee_text(callee, args)));
                self.args(args, names, ind);
                self.out.push(')');
            }
            ExprKind::Update { ty, base, fields, .. } => {
                self.out.push_str(&format!("{ty}(.."));
                self.expr(base, 0, ind);
                for f in fields {
                    self.out.push_str(&format!(", {}: ", f.name));
                    self.expr(&f.value, 0, ind);
                }
                self.out.push(')');
            }
            ExprKind::List { items } => {
                self.out.push('[');
                self.list(items, ind);
                self.out.push(']');
            }
            ExprKind::Dict { items } => {
                self.out.push('{');
                for (k, kv) in items.chunks(2).enumerate() {
                    if k > 0 {
                        self.out.push_str(", ");
                    }
                    self.expr(&kv[0], 0, ind);
                    self.out.push_str(": ");
                    self.expr(&kv[1], 0, ind);
                }
                self.out.push('}');
            }
            ExprKind::MethodCall { recv, name, args, names, .. } => {
                let w = self.wrap;
                self.expr(recv, 8, ind);
                self.wrap = w;
                self.out.push_str(&format!(".{name}("));
                self.args(args, names, ind);
                self.out.push(')');
            }
            ExprKind::Spawn { callee, args, names, .. } => {
                self.out.push_str(&format!("spawn {}(", self.callee_text(callee, args)));
                self.args(args, names, ind);
                self.out.push(')');
            }
            ExprKind::Block { body } => self.block(body, ind, false),
            ExprKind::Scope { body } => {
                self.out.push_str("scope ");
                self.block(body, ind, false);
            }
            ExprKind::With { mode, lock, body } => {
                self.out.push_str(match mode {
                    LockMode::Exclusive => "with ",
                    LockMode::Read => "with read ",
                    LockMode::Write => "with write ",
                });
                self.expr(lock, 0, ind);
                self.out.push(' ');
                self.block(body, ind, false);
            }
            ExprKind::Binary { op, left, right } => {
                let p = prec(e);
                let (lm, rm) = if p == 3 { (4, 4) } else if p == 0 { (1, 0) } else { (p, p + 1) };
                self.expr(left, lm, ind);
                self.out.push_str(&format!(" {} ", op_str(*op)));
                self.expr(right, rm, ind);
            }
            ExprKind::Neg { operand } => {
                self.out.push('-');
                self.expr(operand, 7, ind);
            }
            ExprKind::Not { operand } => {
                self.out.push('!');
                self.expr(operand, 7, ind);
            }
            ExprKind::Field { operand, name, .. } => {
                self.expr(operand, 8, ind);
                self.out.push_str(&format!(".{name}"));
            }
            ExprKind::Try { operand } => {
                self.expr(operand, 8, ind);
                self.out.push('?');
            }
            ExprKind::If { cond, then, els } => {
                self.out.push_str("if ");
                self.expr(cond, 0, ind);
                self.out.push(' ');
                self.block(then, ind, false);
                self.out.push_str(" else ");
                match else_if(els) {
                    Some(next) => self.expr(next, 0, ind),
                    None => self.block(els, ind, false),
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.out.push_str("match ");
                self.expr(scrutinee, 0, ind);
                self.out.push_str(" {\n");
                for a in arms {
                    self.flush(a.pos.line, ind + 1);
                    self.pad(ind + 1);
                    self.out.push_str(&format!("{} => ", pat(&a.pat)));
                    self.expr(&a.body, 0, ind + 1);
                    self.out.push_str(",\n");
                }
                self.pad(ind);
                self.out.push('}');
            }
            _ => {
                // leaves are always inline; an overlong one is printed as is
                if let Some(s) = self.inline(e, 0) {
                    self.out.push_str(&s);
                }
            }
        }
        if paren {
            self.out.push(')');
        }
    }
}

fn named(names: &[String], k: usize, v: String) -> String {
    match names.get(k) {
        Some(n) => format!("{n}: {v}"),
        None => v,
    }
}
