use super::*;

impl Printer {
    pub(super) fn fn_decl(&mut self, f: &FnDecl, ind: usize) {
        if !f.visibility.is_public() {
            self.out.push_str(f.visibility.keyword());
            self.out.push(' ');
        }
        if f.is_override {
            self.out.push_str("override ");
        }
        if let Some(fo) = &f.foreign {
            let lib = fo.lib.as_ref().map_or(String::new(), |l| format!(" \"{l}\""));
            self.out.push_str(&format!("unsafe extern \"C\"{lib} {}", signature("fn", &generic_name(&f.name, &f.type_params), &f.params, &f.ret, &f.needs)));
            return;
        }
        self.out.push_str(&signature("fn", &generic_name(&f.name, &f.type_params), &f.params, &f.ret, &f.needs));
        self.out.push(' ');
        self.static_fn = !f.params.first().is_some_and(|p| p.name == "self");
        self.block(&f.body, ind, true);
    }

    /// A block starting right after the caller's text; ends after `}` (no newline).
    pub(super) fn block(&mut self, b: &Block, ind: usize, allow_inline: bool) {
        let commented = self.comments_within(b);
        if b.stmts.is_empty() && !commented {
            match &b.tail {
                None => {
                    self.out.push_str("{}");
                    return;
                }
                Some(t) if allow_inline => {
                    if let Some(s) = self.inline(t, 0) {
                        if self.col() + s.len() + 4 <= WIDTH {
                            self.out.push_str(&format!("{{ {s} }}"));
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
        self.out.push_str("{\n");
        for s in &b.stmts {
            self.stmt(s, ind + 1);
        }
        if let Some(t) = &b.tail {
            self.flush(t.pos.line, ind + 1);
            self.pad(ind + 1);
            self.expr(t, 0, ind + 1);
            self.out.push('\n');
        }
        self.flush(b.end.line, ind + 1);
        self.pad(ind);
        self.out.push('}');
    }

    pub(super) fn stmt(&mut self, s: &Stmt, ind: usize) {
        let line = match s {
            Stmt::Let { pos, .. } | Stmt::Assert { pos, .. } | Stmt::For { pos, .. } | Stmt::Bind { pos, .. } | Stmt::Assign { pos, .. } | Stmt::Defer { pos, .. } | Stmt::Continue { pos } | Stmt::Break { pos } | Stmt::Return { pos, .. } | Stmt::When { pos, .. } => pos.line,
            Stmt::Expr { expr } => expr.pos.line,
        };
        self.flush(line, ind);
        self.pad(ind);
        match s {
            Stmt::Let { name, mutable, ty, value, .. } => {
                let kw = if *mutable { "var" } else { "let" };
                match ty {
                    Some(t) => self.out.push_str(&format!("{kw} {name}: {} = ", crate::helpers::ty(t))),
                    None => self.out.push_str(&format!("{kw} {name} = ")),
                }
                self.expr(value, 0, ind);
            }
            Stmt::Expr { expr } => self.expr(expr, 0, ind),
            Stmt::Assign { target, value, .. } => {
                self.expr(target, 0, ind);
                self.out.push_str(" = ");
                self.expr(value, 0, ind);
            }
            Stmt::Assert { expr, msg, .. } => {
                self.out.push_str("assert ");
                self.expr(expr, 0, ind);
                if let Some(m) = msg {
                    self.out.push_str(&format!(" {}", nerva_parser::quote_text(m)));
                }
            }
            Stmt::Bind { cap, provider, args, .. } => {
                self.out.push_str(&format!("bind {cap} to {provider}"));
                if !args.is_empty() {
                    self.out.push('(');
                    self.list(args, ind);
                    self.out.push(')');
                }
            }
            Stmt::Defer { .. } => {}
            Stmt::Continue { .. } => self.out.push_str("continue"),
            Stmt::Break { .. } => self.out.push_str("break"),
            Stmt::Return { value, .. } => {
                self.out.push_str("return");
                if let Some(v) = value {
                    self.out.push(' ');
                    self.expr(v, 0, ind);
                }
            }
            Stmt::When { cond, then, .. } => {
                self.out.push_str("if ");
                self.expr(cond, 0, ind);
                self.out.push(' ');
                self.block(then, ind, false);
            }
            Stmt::For { var, iter, body, .. } => {
                self.out.push_str(&format!("for {var} in "));
                self.expr(iter, 0, ind);
                self.out.push(' ');
                self.block(body, ind, false);
            }
        }
        self.out.push('\n');
    }

    /// The arguments of a call: `name: value` for each when the call is named.
    /// A call or list that is too long for the line: one item per line, indented, each followed by a comma.
    pub(super) fn args(&mut self, es: &[Expr], names: &[String], ind: usize) {
        if self.wrap {
            self.wrap = false;
            self.out.push('\n');
            for (k, e) in es.iter().enumerate() {
                self.pad(ind + 1);
                if let Some(n) = names.get(k) {
                    self.out.push_str(&format!("{n}: "));
                }
                self.expr(e, 0, ind + 1);
                self.out.push_str(",\n");
            }
            self.pad(ind);
            return;
        }
        for (k, e) in es.iter().enumerate() {
            if k > 0 {
                self.out.push_str(", ");
            }
            if let Some(n) = names.get(k) {
                self.out.push_str(&format!("{n}: "));
            }
            self.expr(e, 0, ind);
        }
    }

    pub(super) fn list(&mut self, es: &[Expr], ind: usize) {
        if self.wrap {
            return self.args(es, &[], ind);
        }
        for (k, e) in es.iter().enumerate() {
            if k > 0 {
                self.out.push_str(", ");
            }
            self.expr(e, 0, ind);
        }
    }
}
