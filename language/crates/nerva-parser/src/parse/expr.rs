use super::*;

impl P {
    pub(super) fn binary(pos: Pos, op: BinOp, l: Expr, r: Expr) -> Expr {
        Expr { pos, kind: ExprKind::Binary { op, left: Box::new(l), right: Box::new(r) } }
    }

    pub(super) fn expr(&mut self) -> R<Expr> {
        let l = self.or_expr()?;
        if self.at_coalesce() {
            self.bump();
            self.bump();
            let r = self.expr()?;
            return Ok(Self::binary(l.pos, BinOp::Coalesce, l, r));
        }
        Ok(l)
    }

    /// `??` is two adjacent `?` tokens.
    /// At `{`: is this a dictionary literal (RFC-051) and not a block? `{k: v` with a literal or a name as the key (a block never
    /// starts that way), or `{}` where `empty` allows it (a match arm `=> {}` stays an empty block).
    fn dict_ahead(&self, empty: bool) -> bool {
        let at = |n: usize| self.toks.get(self.p + n).map(|t| &t.tok);
        match at(1) {
            Some(Tok::Sym("}")) => empty,
            Some(Tok::Str(_) | Tok::Int(_) | Tok::Dec(_)) => matches!(at(2), Some(Tok::Sym(":"))),
            Some(Tok::Ident(s)) => !KEYWORDS.contains(&s.as_str()) && matches!(at(2), Some(Tok::Sym(":"))),
            _ => false,
        }
    }

    fn at_coalesce(&self) -> bool {
        let (a, b) = (self.cur(), self.toks.get(self.p + 1));
        self.sym("?") && b.is_some_and(|b| matches!(b.tok, Tok::Sym("?")) && b.line == a.line && b.col == a.col + 1)
    }

    fn or_expr(&mut self) -> R<Expr> {
        let mut l = self.and_expr()?;
        while self.eat("||") {
            let r = self.and_expr()?;
            l = Self::binary(l.pos, BinOp::Or, l, r);
        }
        Ok(l)
    }

    pub(super) fn and_expr(&mut self) -> R<Expr> {
        let mut l = self.cmp()?;
        while self.eat("&&") {
            let r = self.cmp()?;
            l = Self::binary(l.pos, BinOp::And, l, r);
        }
        Ok(l)
    }

    pub(super) fn cmp(&mut self) -> R<Expr> {
        let l = self.add()?;
        let op = [("==", BinOp::Eq), ("!=", BinOp::Ne), ("<=", BinOp::Le), (">=", BinOp::Ge), ("<", BinOp::Lt), (">", BinOp::Gt)]
            .into_iter()
            .find(|(s, _)| self.sym(s))
            .map(|(_, o)| o);
        match op {
            Some(op) => {
                self.bump();
                let r = self.add()?;
                Ok(Self::binary(l.pos, op, l, r))
            }
            None => Ok(l),
        }
    }

    pub(super) fn add(&mut self) -> R<Expr> {
        let mut l = self.mul()?;
        loop {
            let op = if self.sym("+") { BinOp::Add } else if self.sym("-") { BinOp::Sub } else { return Ok(l) };
            self.bump();
            let r = self.mul()?;
            l = Self::binary(l.pos, op, l, r);
        }
    }

    pub(super) fn mul(&mut self) -> R<Expr> {
        let mut l = self.postfix()?;
        while self.eat("*") {
            let r = self.postfix()?;
            l = Self::binary(l.pos, BinOp::Mul, l, r);
        }
        Ok(l)
    }

    pub(super) fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            if self.at_coalesce() {
                return Ok(e);
            }
            if self.eat("?") {
                e = Expr { pos: e.pos, kind: ExprKind::Try { operand: Box::new(e) } };
            } else if self.sym(".") {
                self.bump();
                let (name, name_pos) = self.name()?;
                if self.eat("(") {
                    let (args, names, arg_name_pos) = self.call_args()?;
                    e = Expr { pos: e.pos, kind: ExprKind::MethodCall { recv: Box::new(e), name, name_pos, args, names, arg_name_pos } };
                    continue;
                }
                e = Expr { pos: e.pos, kind: ExprKind::Field { operand: Box::new(e), name, name_pos } };
            } else if let Tok::Sym("[") = self.cur().tok {
                let t = self.cur();
                return Err(Diagnostic::error("E0001", &self.file, t.line, t.col, "Nerva has no indexing")
                    .fix("Nerva has no indexing: take an item with `get(xs, i)` (an Option, unwrap with `match`)"));
            } else {
                return Ok(e);
            }
        }
    }

    /// The arguments of a call after its `(`: `a, b` or `x: a, y: b` (`x:` alone is `x: x`; the names are all written or none, E0634 otherwise); eats the `)`.
    fn call_args(&mut self) -> R<(Vec<Expr>, Vec<String>, Vec<Pos>)> {
        let (mut args, mut names, mut name_pos) = (vec![], vec![], vec![]);
        while !self.sym(")") {
            let named = match (&self.cur().tok, self.toks.get(self.p + 1).map(|t| &t.tok)) {
                (Tok::Ident(n), Some(Tok::Sym(":"))) if !KEYWORDS.contains(&n.as_str()) && !n.contains('.') => Some(n.clone()),
                _ => None,
            };
            if let Some(n) = named {
                name_pos.push(self.pos());
                self.bump();
                self.bump();
                names.push(n.clone());
                // `x:` before `,` or `)` is `x: x`; the formatter writes it out
                if self.sym(",") || self.sym(")") {
                    args.push(Expr { pos: name_pos[name_pos.len() - 1], kind: ExprKind::Var { name: n } });
                    if !self.eat(",") {
                        break;
                    }
                    continue;
                }
            } else if !names.is_empty() {
                let at = self.cur().clone();
                return Err(Diagnostic::error("E0634", &self.file, at.line, at.col, "this argument has no name after named ones: a call writes every argument's name or none").fix("write `name: value` for every argument"));
            }
            args.push(self.expr()?);
            if !self.eat(",") {
                break;
            }
        }
        self.want(")")?;
        if !names.is_empty() && names.len() != args.len() {
            let at = self.pos();
            return Err(Diagnostic::error("E0634", &self.file, at.line, at.col, "a call writes every argument's name or none").fix("write `name: value` for every argument"));
        }
        Ok((args, names, name_pos))
    }

    pub(super) fn primary(&mut self) -> R<Expr> {
        let pos = self.pos();
        let kind = match self.cur().tok.clone() {
            Tok::Int(value) => {
                self.bump();
                ExprKind::Int { value }
            }
            Tok::Str(value) => {
                self.bump();
                ExprKind::Str { value }
            }
            Tok::Dec(value) => {
                self.bump();
                ExprKind::Dec { value }
            }
            Tok::Sym("(") => {
                self.bump();
                if self.eat(")") {
                    return Ok(Expr { pos, kind: ExprKind::Unit });
                }
                let e = self.expr()?;
                self.want(")")?;
                return Ok(e);
            }
            Tok::Sym("[") => {
                self.bump();
                let mut items = vec![];
                while !self.sym("]") {
                    items.push(self.expr()?);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.want("]")?;
                ExprKind::List { items }
            }
            Tok::Sym("{") if self.dict_ahead(true) => {
                self.bump();
                let mut items = vec![];
                while !self.sym("}") {
                    items.push(self.expr()?);
                    self.want(":")?;
                    items.push(self.expr()?);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.want("}")?;
                ExprKind::Dict { items }
            }
            Tok::Sym("-") => {
                self.bump();
                let e = self.postfix()?;
                return Ok(Expr { pos, kind: ExprKind::Neg { operand: Box::new(e) } });
            }
            Tok::Sym("!") => {
                self.bump();
                let e = self.postfix()?;
                return Ok(Expr { pos, kind: ExprKind::Not { operand: Box::new(e) } });
            }
            Tok::Ident(s) if s == "true" || s == "false" => {
                self.bump();
                ExprKind::Bool { value: s == "true" }
            }
            Tok::Ident(s) if s == "if" => {
                self.bump();
                let cond = Box::new(self.expr()?);
                let then = self.block()?;
                self.if_else(cond, then)?
            }
            Tok::Ident(s) if s == "scope" && matches!(self.toks[self.p + 1].tok, Tok::Sym("{")) => {
                self.bump();
                // a task scope joins its tasks on the way out: no `continue` or `break` crosses it
                let loops = std::mem::take(&mut self.loops);
                let body = self.block();
                self.loops = loops;
                ExprKind::Scope { body: body? }
            }
            Tok::Ident(s) if s == "with" => {
                self.bump();
                // `read` and `write` are only modes when a lock expression follows; `with read {` locks a variable named read
                let next_is_block = matches!(self.toks[self.p + 1].tok, Tok::Sym("{"));
                let mode = match &self.cur().tok {
                    Tok::Ident(m) if m == "read" && !next_is_block => LockMode::Read,
                    Tok::Ident(m) if m == "write" && !next_is_block => LockMode::Write,
                    _ => LockMode::Exclusive,
                };
                if mode != LockMode::Exclusive {
                    self.bump();
                }
                let lock = Box::new(self.expr()?);
                let loops = std::mem::take(&mut self.loops);
                let body = self.block();
                self.loops = loops;
                ExprKind::With { mode, lock, body: body? }
            }
            Tok::Ident(s) if s == "spawn" => {
                self.bump();
                let call = self.postfix()?;
                match call.kind {
                    ExprKind::Call { callee, args, names, .. } => ExprKind::Spawn { callee, callee_pos: call.pos, args, names },
                    _ => return Err(Diagnostic::error("E0001", &self.file, call.pos.line, call.pos.col, "`spawn` needs a function call, like `spawn Class.fn(x)`")),
                }
            }
            Tok::Ident(s) if s == "match" => {
                self.bump();
                let scrutinee = Box::new(self.expr()?);
                self.want("{")?;
                let mut arms = vec![];
                while !self.eat("}") {
                    let apos = self.pos();
                    let pat = self.pat()?;
                    self.want("=>")?;
                    let body = if self.sym("{") && !self.dict_ahead(false) {
                        let at = self.pos();
                        Expr { pos: at, kind: ExprKind::Block { body: self.block()? } }
                    } else {
                        self.expr()?
                    };
                    arms.push(Arm { pos: apos, pat, body });
                    self.eat(",");
                }
                ExprKind::Match { scrutinee, arms }
            }
            Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => {
                self.bump();
                let s = match (s.strip_prefix("self."), &self.cur_class) {
                    (Some(rest), Some(class)) if self.static_fn && !rest.is_empty() && !rest.contains('.') => {
                        self.self_sites.push(pos);
                        format!("{class}.{rest}")
                    }
                    _ => s,
                };
                if self.eat("(") {
                    if self.sym("..") {
                        return self.update(s, pos);
                    }
                    let (args, names, name_pos) = self.call_args()?;
                    ExprKind::Call { callee: s, args, names, name_pos }
                } else {
                    ExprKind::Var { name: s }
                }
            }
            _ => return self.fail("an expression"),
        };
        Ok(Expr { pos, kind })
    }
}

impl P {
    /// `Type(..base, field: value, ...)` after the `(` (RFC-047): a copy of `base` with those fields replaced.
    fn update(&mut self, ty: String, pos: Pos) -> R<Expr> {
        self.want("..")?;
        let base = Box::new(self.expr()?);
        let mut fields = vec![];
        while self.eat(",") {
            if self.sym(")") {
                break;
            }
            let (name, fpos) = self.name()?;
            self.want(":")?;
            fields.push(UpdateField { name, pos: fpos, value: self.expr()? });
        }
        self.want(")")?;
        Ok(Expr { pos, kind: ExprKind::Update { ty, ty_pos: pos, base, fields } })
    }

    /// The `else` part of an `if`: `else if` is sugar for an `else` block holding one `if`.
    pub(super) fn if_else(&mut self, cond: Box<Expr>, then: Block) -> R<ExprKind> {
        self.want_kw("else")?;
        let els = if self.kw("if") {
            let at = self.pos();
            let nested = self.primary()?;
            Block { pos: at, end: at, stmts: vec![], tail: Some(Box::new(nested)) }
        } else {
            self.block()?
        };
        Ok(ExprKind::If { cond, then, els })
    }
}
