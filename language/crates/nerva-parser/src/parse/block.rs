use super::*;

impl P {
    pub(super) fn block(&mut self) -> R<Block> {
        let pos = self.want("{")?;
        let (mut stmts, mut tail) = (vec![], None);
        let mut end: Pos;
        loop {
            while self.eat(";") {}
            end = self.pos();
            if self.eat("}") {
                break;
            }
            let spos = self.pos();
            if self.kw("let") {
                self.bump();
                let (name, npos) = self.name()?;
                let ty = if self.eat(":") { Some(self.type_ref()?) } else { None };
                self.want("=")?;
                stmts.push(Stmt::Let { name, pos: npos, ty, value: self.expr()? });
            } else if self.kw("return") {
                let at = self.cur().clone();
                self.bump();
                if !self.ret_ok {
                    return Err(Diagnostic::error("E0714", &self.file, at.line, at.col, "`return` is only allowed inside a function").fix("a test or a field initialiser has no function to leave"));
                }
                // a value only when it starts on the `return` line
                let value = if self.sym("}") || self.sym(";") || self.cur().line != at.line { None } else { Some(self.expr()?) };
                stmts.push(Stmt::Return { pos: spos, value });
            } else if self.kw("if") {
                self.bump();
                let cond = self.expr()?;
                let then = self.block()?;
                if self.kw("else") {
                    let kind = self.if_else(Box::new(cond), then)?;
                    let e = Expr { pos: spos, kind };
                    while self.eat(";") {}
                    end = self.pos();
                    if self.eat("}") {
                        tail = Some(Box::new(e));
                        break;
                    }
                    stmts.push(Stmt::Expr { expr: e });
                } else {
                    stmts.push(Stmt::When { pos: spos, cond, then });
                }
            } else if self.kw("assert") {
                self.bump();
                let expr = self.expr()?;
                // a plain string literal on the expression's last line is the reason shown when it fails
                let msg = match &self.cur().tok {
                    Tok::Str(m) if self.cur().line == self.toks[self.p - 1].line => Some(m.clone()),
                    _ => None,
                };
                if msg.is_some() {
                    self.bump();
                }
                stmts.push(Stmt::Assert { pos: spos, expr, msg });
            } else if self.kw("for") {
                self.bump();
                let (var, var_pos) = self.name()?;
                self.want_kw("in")?;
                let iter = self.expr()?;
                stmts.push(Stmt::For { pos: spos, var, var_pos, iter, body: self.block()? });
            } else if self.kw("bind") {
                self.bump();
                let (cap, cap_pos) = self.ref_name()?;
                self.want_kw("to")?;
                let (provider, provider_pos) = self.ref_name()?;
                let mut args = vec![];
                if self.eat("(") {
                    while !self.sym(")") {
                        args.push(self.expr()?);
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.want(")")?;
                }
                stmts.push(Stmt::Bind { pos: spos, cap, cap_pos, provider, provider_pos, args });
            } else {
                let e = self.expr()?;
                if self.sym("=") {
                    let at = self.cur().clone();
                    let field_path = matches!(&e.kind, ExprKind::Var { name } if name.contains('.')) || matches!(e.kind, ExprKind::Field { .. });
                    if !field_path {
                        return Err(Diagnostic::error("E0711", &self.file, at.line, at.col, "only a field of a class instance can be assigned (`obj.field = e`)").fix("bind a new name with `let x = e`; a local, a record field and a list element cannot be assigned"));
                    }
                    self.bump();
                    stmts.push(Stmt::Assign { pos: spos, target: e, value: self.expr()? });
                    continue;
                }
                while self.eat(";") {}
                end = self.pos();
                if self.eat("}") {
                    tail = Some(Box::new(e));
                    break;
                }
                stmts.push(Stmt::Expr { expr: e });
            }
        }
        Ok(Block { pos, end, stmts, tail })
    }
}
