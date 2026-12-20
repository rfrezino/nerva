use super::*;

/// A function's name, position, parameters, result type and needs.
type FnHeader = (String, Pos, Vec<Param>, Option<TypeRef>, Vec<Need>);

impl P {
    pub(super) fn import_decl(&mut self) -> R<Item> {
        self.want_kw("import")?;
        let pos = self.pos();
        match &self.cur().tok {
            Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => {
                let path = s.clone();
                self.bump();
                let mut im = ImportDecl { path, pos, from: None, version: None, alias: None };
                if self.kw("from") {
                    self.bump();
                    im.from = Some(self.import_word("a package `owner.name`", true)?);
                    if !self.kw("version") {
                        return self.import_partial();
                    }
                    self.bump();
                    let Tok::Str(v) = &self.cur().tok else { return self.fail("a version requirement string") };
                    im.version = Some(v.clone());
                    self.bump();
                    if !self.kw("as") {
                        return self.import_partial();
                    }
                    self.bump();
                    im.alias = Some(self.name()?.0);
                } else if self.kw("version") || self.kw("as") {
                    return self.import_partial();
                }
                Ok(Item::Import(im))
            }
            _ => self.fail("a module path"),
        }
    }

    fn import_word(&mut self, want: &str, dotted: bool) -> R<String> {
        match &self.cur().tok {
            Tok::Ident(s) if s.contains('.') == dotted && !KEYWORDS.contains(&s.as_str()) => {
                let s = s.clone();
                self.bump();
                Ok(s)
            }
            _ => self.fail(want),
        }
    }

    fn import_partial<T>(&self) -> R<T> {
        self.fail("`from <owner.name> version \"<req>\" as <alias>` (an import with `from` needs `version` and `as`)")
    }

    /// `<T, U>` after the name of a function or a record type: the type parameters (RFC-059).
    fn type_params(&mut self) -> R<Vec<String>> {
        let mut out = vec![];
        if self.eat("<") {
            loop {
                let (n, p) = self.name()?;
                if out.contains(&n) {
                    return Err(Diagnostic::error("E0103", &self.file, p.line, p.col, format!("type parameter `{n}` is already defined")));
                }
                out.push(n);
                if !self.eat(",") {
                    break;
                }
            }
            self.want(">")?;
        }
        Ok(out)
    }

    pub(super) fn type_ref(&mut self) -> R<TypeRef> {
        let (name, pos) = self.ref_name()?;
        let mut args = vec![];
        if self.eat("<") {
            loop {
                args.push(self.type_ref()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.want(">")?;
        }
        Ok(TypeRef { name, args, pos })
    }

    pub(super) fn type_decl(&mut self) -> R<Item> {
        self.want_kw("type")?;
        let (name, pos) = self.name()?;
        let type_params = self.type_params()?;
        if self.eat("{") {
            let mut fields = vec![];
            while !self.eat("}") {
                let (fname, fpos) = self.name()?;
                self.want(":")?;
                fields.push(Param { name: fname, pos: fpos, ty: self.type_ref()? });
                if !self.eat(",") {
                    self.want("}")?;
                    break;
                }
            }
            return Ok(Item::Record(RecordDecl { name, pos, type_params, fields, class: None, extends: None, extends_pos: None }));
        }
        if !type_params.is_empty() {
            return self.fail("`{` (only a record type takes type parameters)");
        }
        self.want("=")?;
        let leading = self.eat("|");
        let first = self.type_ref()?;
        if !leading && !self.sym("|") && !self.sym("(") {
            return Ok(Item::Type(TypeDecl { name, pos, body: TypeBody::Alias { inner: first } }));
        }
        let mut variants = vec![self.variant_of(first.name, first.pos, !first.args.is_empty())];
        while self.eat("|") {
            // a trailing `|` ends the list; the checker reports a list left with fewer than two variants (E0206)
            if !matches!(&self.cur().tok, Tok::Ident(s) if !KEYWORDS.contains(&s.as_str())) {
                break;
            }
            let (vname, vpos) = self.name()?;
            variants.push(self.variant_of(vname, vpos, false));
        }
        Ok(Item::Type(TypeDecl { name, pos, body: TypeBody::Enum { variants } }))
    }

    /// A written payload `(...)` is skipped here and kept as a flag for the checker's E0206.
    fn variant_of(&mut self, name: String, pos: Pos, mut payload: bool) -> Variant {
        if self.sym("(") {
            payload = true;
            let mut depth = 0;
            loop {
                if self.sym("(") {
                    depth += 1;
                } else if self.sym(")") {
                    depth -= 1;
                }
                self.bump();
                if depth == 0 || matches!(self.cur().tok, Tok::Eof) {
                    break;
                }
            }
        }
        Variant { name, pos, payload }
    }

    pub(super) fn fn_header(&mut self) -> R<FnHeader> {
        self.want_kw("fn")?;
        let (name, pos) = self.name()?;
        self.tparams = self.type_params()?;
        self.want("(")?;
        let mut params = vec![];
        while !self.sym(")") {
            let (pname, ppos) = self.name()?;
            if pname == "self" && params.is_empty() && !self.sym(":") {
                // an instance function: `self` is typed as its class (`lower` names the class)
                params.push(Param { name: pname, pos: ppos, ty: TypeRef { name: "Self".into(), args: vec![], pos: ppos } });
                if !self.eat(",") {
                    break;
                }
                continue;
            }
            if pname == "self" {
                return Err(Diagnostic::error("E0001", &self.file, ppos.line, ppos.col, "`self` is the first parameter of an instance function and takes no type").fix("write `self` first, without `: Type`"));
            }
            self.want(":")?;
            params.push(Param { name: pname, pos: ppos, ty: self.type_ref()? });
            if !self.eat(",") {
                break;
            }
        }
        self.want(")")?;
        let ret = if self.eat("->") { Some(self.type_ref()?) } else { None };
        let mut needs = vec![];
        if self.kw("needs") {
            self.bump();
            loop {
                let (name, pos) = self.ref_name()?;
                needs.push(Need { name, pos });
                if !self.eat(",") {
                    break;
                }
            }
        }
        Ok((name, pos, params, ret, needs))
    }

    pub(super) fn fn_decl_inner(&mut self) -> R<FnDecl> {
        let (name, pos, params, ret, needs) = self.fn_header()?;
        let type_params = std::mem::take(&mut self.tparams);
        self.ret_ok = true;
        self.static_fn = !params.first().is_some_and(|p| p.name == "self");
        self.self_sites.clear();
        let body = self.block();
        self.ret_ok = false;
        let self_sites = std::mem::take(&mut self.self_sites);
        Ok(FnDecl { name, pos, type_params, params, ret, needs, body: body?, foreign: None, visibility: Visibility::Public, is_override: false, class_pos: None, self_sites })
    }

    /// `unsafe extern "C" ["lib"] fn name(...) -> T needs X` — a declaration without a body.
    pub(super) fn foreign_decl(&mut self) -> R<FnDecl> {
        self.want_kw("unsafe")?;
        self.want_kw("extern")?;
        match &self.cur().tok {
            Tok::Str(s) if s == "C" => self.bump(),
            _ => return self.fail("\"C\" (only the C ABI is supported)"),
        }
        let lib = match &self.cur().tok {
            Tok::Str(s) => {
                let s = s.clone();
                self.bump();
                Some(s)
            }
            _ => None,
        };
        let (name, pos, params, ret, needs) = self.fn_header()?;
        let type_params = std::mem::take(&mut self.tparams);
        let body = Block { pos, end: pos, stmts: vec![], tail: None };
        Ok(FnDecl { name, pos, type_params, params, ret, needs, body, foreign: Some(Foreign { lib }), visibility: Visibility::Public, is_override: false, class_pos: None, self_sites: vec![] })
    }

    pub(super) fn fn_decl(&mut self) -> R<Item> {
        Ok(Item::Fn(self.fn_decl_inner()?))
    }

    pub(super) fn contract_decl(&mut self) -> R<Item> {
        self.want_kw("contract")?;
        let (name, pos) = self.name()?;
        self.want("{")?;
        let mut ops = vec![];
        let mut end: Pos;
        while !{
            end = self.pos();
            self.eat("}")
        } {
            let (name, pos, params, ret, needs) = self.fn_header()?;
            if !std::mem::take(&mut self.tparams).is_empty() {
                return Err(Diagnostic::error("E0001", &self.file, pos.line, pos.col, "a contract operation cannot have type parameters").fix("only a function or a record type is generic"));
            }
            if params.first().is_some_and(|p| p.name == "self") {
                return Err(Diagnostic::error("E0001", &self.file, pos.line, pos.col, "a contract operation has no `self`").fix("remove `self`; contract operations are not instance functions"));
            }
            ops.push(OpSig { name, pos, params, ret, needs });
        }
        Ok(Item::Contract(ContractDecl { name, pos, ops, end }))
    }

    pub(super) fn class_decl(&mut self) -> R<Item> {
        let kind = if self.kw("usecase") {
            DeclKind::Usecase
        } else if self.kw("infra") {
            DeclKind::Infra
        } else if self.kw("host") {
            DeclKind::Host
        } else {
            DeclKind::Class
        };
        self.want_kw(kind.keyword())?;
        let (name, pos) = self.name()?;
        self.cur_class = Some(name.clone());
        let mut description = None;
        if kind != DeclKind::Class {
            if let Tok::Str(d) = &self.cur().tok {
                description = Some(d.clone());
                self.bump();
            }
        }
        let (mut extends, mut extends_pos) = (None, None);
        if self.kw("extends") {
            self.bump();
            let (parent, ppos) = self.ref_name()?;
            if self.sym(",") {
                let t = self.cur();
                return Err(Diagnostic::error("E0704", &self.file, t.line, t.col, "a class extends one class").fix("single inheritance only: keep one parent and share code through a function"));
            }
            (extends, extends_pos) = (Some(parent), Some(ppos));
        }
        let mut satisfies = vec![];
        if self.kw("satisfies") {
            self.bump();
            loop {
                let (name, pos) = self.ref_name()?;
                satisfies.push(ContractRef { name, pos });
                if !self.eat(",") {
                    break;
                }
            }
        }
        let (mut fills, mut fills_pos) = (None, None);
        if self.kw("fills") {
            self.bump();
            // `solution.slot`: the lexer reads the dotted name as one identifier, as in `alias.Name`
            let (slot, spos) = self.ref_name()?;
            (fills, fills_pos) = (Some(slot), Some(spos));
        }
        let mut needs = vec![];
        if self.kw("needs") {
            self.bump();
            loop {
                let (name, pos) = self.ref_name()?;
                needs.push(Need { name, pos });
                if !self.eat(",") {
                    break;
                }
            }
        }
        let lib = if self.kw("from") {
            self.bump();
            match &self.cur().tok {
                Tok::Str(l) => {
                    let l = l.clone();
                    self.bump();
                    Some(l)
                }
                _ => return self.fail("a library name in quotes"),
            }
        } else {
            None
        };
        self.want("{")?;
        let mut members = vec![];
        let end = loop {
            let at = self.pos();
            if self.eat("}") {
                break at;
            }
            if self.kw("test") {
                // a test is outside the class: `Self` means nothing in it
                let class = self.cur_class.take();
                let Item::Test(t) = self.test_decl()? else { unreachable!() };
                self.cur_class = class;
                members.push(Member::Test(t));
            } else if self.kw("private") || self.kw("protected") || self.kw("readonly") || self.kw("field") || self.kw("override") {
                let vis = if self.kw("private") {
                    self.bump();
                    Visibility::Private
                } else if self.kw("protected") {
                    self.bump();
                    Visibility::Protected
                } else {
                    Visibility::Public
                };
                if self.kw("private") || self.kw("protected") {
                    let t = self.cur();
                    return Err(Diagnostic::error("E0001", &self.file, t.line, t.col, "a member is private or protected, not both").fix("keep one of `private` and `protected`"));
                }
                let is_override = self.kw("override");
                if is_override {
                    if vis == Visibility::Private {
                        let t = self.cur();
                        return Err(Diagnostic::error("E0001", &self.file, t.line, t.col, "a private function cannot be overridden").fix("remove `private` or `override`"));
                    }
                    self.bump();
                }
                let readonly = self.kw("readonly");
                if readonly && !is_override {
                    self.bump();
                } else if readonly {
                    let t = self.cur();
                    return Err(Diagnostic::error("E0001", &self.file, t.line, t.col, "`override` applies to a function").fix("write `override fn name(...)`"));
                }
                if self.kw("field") {
                    self.bump();
                    let (fname, fpos) = self.name()?;
                    self.want(":")?;
                    let ty = self.type_ref()?;
                    let init = if self.eat("=") { Some(self.expr()?) } else { None };
                    members.push(Member::Field(FieldDecl { name: fname, pos: fpos, ty, visibility: vis, readonly, init }));
                    continue;
                }
                if readonly {
                    let t = self.cur();
                    return Err(Diagnostic::error("E0001", &self.file, t.line, t.col, "`readonly` applies to a field").fix("write `readonly field name: Type`"));
                }
                if is_override && !self.kw("fn") {
                    return self.fail("`fn` after `override`");
                }
                let mut d = if self.kw("fn") {
                    self.fn_decl_inner()?
                } else if self.kw("unsafe") {
                    self.foreign_decl()?
                } else {
                    return self.fail(&format!("`fn`, `unsafe` or `field` after `{}`", vis.keyword()));
                };
                d.visibility = vis;
                d.is_override = is_override;
                members.push(Member::Fn(d));
            } else if self.kw("public") {
                let t = self.cur();
                return Err(Diagnostic::error("E0001", &self.file, t.line, t.col, "public is the default; write nothing").fix("remove `public`"));
            } else if self.kw("fn") {
                members.push(Member::Fn(self.fn_decl_inner()?));
            } else if self.kw("unsafe") {
                members.push(Member::Fn(self.foreign_decl()?));
            } else {
                return self.fail("`fn`, `unsafe`, `test` or `}`");
            }
        };
        self.cur_class = None;
        Ok(Item::Class(ClassDecl { kind, name, pos, description, extends, extends_pos, satisfies, fills, fills_pos, needs, lib, members, end }))
    }

    pub(super) fn app_decl(&mut self) -> R<Item> {
        self.want_kw("composition")?;
        let (name, pos) = self.name()?;
        self.want("{")?;
        let (mut binds, mut start, mut extra_starts) = (vec![], None, vec![]);
        while !self.eat("}") {
            if self.kw("bind") {
                self.bump();
                let (contract, contract_pos) = self.ref_name()?;
                self.want_kw("to")?;
                let (implementation, impl_pos) = self.ref_name()?;
                binds.push(BindDecl { contract, contract_pos, implementation, impl_pos });
            } else if self.kw("start") {
                self.bump();
                // a host name (`start Http`, runs `Http.run`) or a qualified function `Class.fn`
                let pos = self.pos();
                let name = match &self.cur().tok {
                    Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => s.clone(),
                    _ => return self.fail("a host name or a qualified function name like `Class.fn`"),
                };
                self.bump();
                let need = Need { name, pos };
                if start.is_some() {
                    extra_starts.push(need);
                } else {
                    start = Some(need);
                }
            } else {
                return self.fail("`bind`, `start` or `}`");
            }
        }
        Ok(Item::Application(AppDecl { name, pos, binds, start, extra_starts }))
    }

    pub(super) fn test_for_decl(&mut self) -> R<Item> {
        let pos = self.want_kw("test")?;
        self.want_kw("for")?;
        let (target, target_pos) = self.ref_name()?;
        self.want("{")?;
        let mut tests = vec![];
        let mut setup = None;
        let mut teardown = None;
        let mut end: Pos;
        while !{
            end = self.pos();
            self.eat("}")
        } {
            if self.kw("setup") && setup.is_none() && tests.is_empty() {
                self.bump();
                let b = self.block()?;
                if b.tail.is_some() {
                    return self.fail("only statements in `setup`");
                }
                setup = Some(b);
                continue;
            }
            if self.kw("teardown") && teardown.is_none() && tests.is_empty() {
                self.bump();
                let mut b = self.block()?;
                // the last call is a statement here, not a value
                if let Some(t) = b.tail.take() {
                    b.stmts.push(Stmt::Expr { expr: *t });
                }
                teardown = Some(b);
                continue;
            }
            let Item::Test(t) = self.test_decl()? else { unreachable!() };
            tests.push(t);
        }
        Ok(Item::TestFor(TestForDecl { target, pos, target_pos, setup, teardown, tests, end }))
    }

    pub(super) fn test_decl(&mut self) -> R<Item> {
        self.want_kw("test")?;
        let (func, func_pos) = if self.kw("fn") {
            self.bump();
            let (n, p) = self.name()?;
            (Some(n), Some(p))
        } else {
            (None, None)
        };
        let pos = self.pos();
        let Tok::Str(name) = &self.cur().tok else { return self.fail("a quoted test description") };
        let name = name.clone();
        self.bump();
        let each = if self.kw("each") { Some(self.each_rows()?) } else { None };
        Ok(Item::Test(TestDecl { name, func, each, row: None, target: None, file: self.file.clone(), pos, body: self.block()?, func_pos, target_pos: None }))
    }

    /// `each (a, b) { 1, 2; 3, 4; }`: every row holds one expression per name.
    fn each_rows(&mut self) -> R<Each> {
        self.want_kw("each")?;
        self.want("(")?;
        let mut names = vec![self.name()?.0];
        while self.eat(",") {
            names.push(self.name()?.0);
        }
        self.want(")")?;
        self.want("{")?;
        let mut rows = vec![];
        while !self.eat("}") {
            let first = self.cur().clone();
            let mut row = vec![self.expr()?];
            while self.eat(",") {
                row.push(self.expr()?);
            }
            if row.len() != names.len() {
                let n = row.len();
                let msg = format!("row has {n} value{}, {} expected", if n == 1 { "" } else { "s" }, names.len());
                return Err(Diagnostic::error("E0001", &self.file, first.line, first.col, msg));
            }
            self.want(";")?;
            rows.push(row);
        }
        if rows.is_empty() {
            return self.fail("at least one row");
        }
        Ok(Each { names, rows })
    }
}
