use crate::ast::*;

pub fn lower(p: &Program) -> Program {
    // a class that is extended is a type even without fields
    let extended: std::collections::HashSet<&str> =
        p.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Class(c) = i { c.extends.as_deref() } else { None }).collect();
    let files = p
        .files
        .iter()
        .map(|f| {
            let mut items = vec![];
            for item in &f.items {
                if let Item::TestFor(t) = item {
                    items.extend(t.tests.iter().flat_map(|d| expand(d, t.setup.as_ref(), t.teardown.as_ref(), Some((&t.target, t.target_pos)))).map(Item::Test));
                    continue;
                }
                let Item::Class(c) = item else {
                    items.push(item.clone());
                    continue;
                };
                // a usecase keeps its declaration (kind, description) for the checker, graph and IR (RFC-038 D10)
                if c.kind != DeclKind::Class {
                    items.push(item.clone());
                }
                let mut fns = vec![];
                let fields: Vec<FieldDecl> = c.members.iter().filter_map(|m| if let Member::Field(f) = m { Some(f.clone()) } else { None }).collect();
                if !fields.is_empty() || c.extends.is_some() || extended.contains(c.name.as_str()) {
                    let params = fields.iter().map(|f| Param { name: f.name.clone(), pos: f.pos, ty: f.ty.clone() }).collect();
                    items.push(Item::Record(RecordDecl { name: c.name.clone(), pos: c.pos, type_params: vec![], fields: params, class: Some(fields), extends: c.extends.clone(), extends_pos: c.extends_pos }));
                }
                for m in &c.members {
                    let mut m = m.clone();
                    if let Member::Fn(d) = &mut m {
                        // the class's `needs` are every function's (not a foreign one's: it declares capabilities)
                        if d.foreign.is_none() {
                            for n in &c.needs {
                                if !d.needs.iter().any(|x| x.name == n.name) {
                                    d.needs.push(n.clone());
                                }
                            }
                        }
                        // `self` is typed as the class
                        if let Some(p) = d.params.first_mut().filter(|p| p.name == "self" && p.ty.name == "Self") {
                            p.ty.name = c.name.clone();
                        }
                    }
                    if let (Member::Fn(d), Some(lib)) = (&mut m, &c.lib) {
                        if let Some(fo) = d.foreign.as_mut().filter(|fo| fo.lib.is_none()) {
                            fo.lib = Some(lib.clone());
                        }
                    }
                    match &m {
                        // an infra helper is private plumbing: a plain function, not a contract operation (RFC-038 D4)
                        Member::Fn(d) if c.kind == DeclKind::Infra && !c.satisfies.is_empty() && !d.visibility.is_public() => {
                            items.push(Item::Fn(FnDecl { name: format!("{}.{}", c.name, d.name), class_pos: Some(c.pos), ..d.clone() }))
                        }
                        Member::Fn(d) if !c.satisfies.is_empty() => fns.push(d.clone()),
                        Member::Fn(d) => items.push(Item::Fn(FnDecl { name: format!("{}.{}", c.name, d.name), class_pos: Some(c.pos), ..d.clone() })),
                        Member::Test(t) => items.push(Item::Test(t.clone())),
                        Member::Field(_) => {}
                    }
                }
                if !c.satisfies.is_empty() {
                    items.push(Item::Implementation(ImplDecl { name: c.name.clone(), pos: c.pos, contracts: c.satisfies.clone(), fns }));
                }
            }
            for item in &mut items {
                match item {
                    Item::Fn(d) => fix_block(&mut d.body, true),
                    Item::Implementation(i) => i.fns.iter_mut().for_each(|d| fix_block(&mut d.body, true)),
                    Item::Test(t) => fix_block(&mut t.body, false),
                    _ => {}
                }
            }
            SourceFile { name: f.name.clone(), items, external: f.external }
        })
        .collect();
    Program { files }
}

/// At the top of a function (`tail`: the body, and the branches of an `if` that ends it) `return e` and a guard
/// `if c { ...; return e }` become plain expressions: the guard's `else` holds the rest of the block, so a recursive
/// call after a guard is still a tail call. Anywhere else (a `for`, a `match` arm, a `let`) `return` stays a statement
/// that leaves the function at run time. An `if` with no `else` gets an empty one. No `Stmt::When` is left.
fn fix_block(b: &mut Block, tail: bool) {
    // a guard is decided before its block is rewritten: its last statement is a `return`
    let guard: Vec<bool> = b.stmts.iter().map(|s| tail && matches!(s, Stmt::When { then, .. } if matches!(then.stmts.last(), Some(Stmt::Return { .. })))).collect();
    for (s, g) in b.stmts.iter_mut().zip(&guard) {
        match s {
            Stmt::Let { value, .. } | Stmt::Assert { expr: value, .. } | Stmt::Assign { value, .. } | Stmt::Expr { expr: value } => fix_expr(value, false),
            Stmt::Bind { args, .. } => args.iter_mut().for_each(|a| fix_expr(a, false)),
            Stmt::For { iter, body, .. } => {
                fix_expr(iter, false);
                fix_block(body, false);
            }
            Stmt::Continue { .. } | Stmt::Break { .. } => {}
            Stmt::Defer { body, .. } => fix_block(body, false),
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    fix_expr(v, false);
                }
            }
            Stmt::When { cond, then, .. } => {
                fix_expr(cond, false);
                fix_block(then, *g);
            }
        }
    }
    if let Some(t) = &mut b.tail {
        fix_expr(t, tail);
    }
    let (stmts, tail_expr) = fold(std::mem::take(&mut b.stmts), guard, b.tail.take(), b.end, tail);
    b.stmts = stmts;
    b.tail = tail_expr;
}

fn fold(stmts: Vec<Stmt>, guard: Vec<bool>, tail: Option<Box<Expr>>, end: Pos, top: bool) -> (Vec<Stmt>, Option<Box<Expr>>) {
    let mut out = vec![];
    let mut it = stmts.into_iter().zip(guard);
    while let Some((s, g)) = it.next() {
        match s {
            // at the top of the function a `return` that ends the block is its value; one with code after it stays a statement (the checker warns)
            Stmt::Return { value, .. } if top && it.len() == 0 && tail.is_none() => return (out, value.map(Box::new)),
            Stmt::When { pos, cond, then } if g => {
                let (rest, flags): (Vec<Stmt>, Vec<bool>) = it.collect::<Vec<_>>().into_iter().unzip();
                let (rs, rt) = fold(rest, flags, tail, end, top);
                let els = Block { pos, end, stmts: rs, tail: rt };
                return (out, Some(Box::new(Expr { pos, kind: ExprKind::If { cond: Box::new(cond), then, els } })));
            }
            Stmt::When { pos, cond, then } => {
                let els = Block { pos: then.end, end: then.end, stmts: vec![], tail: None };
                out.push(Stmt::Expr { expr: Expr { pos, kind: ExprKind::If { cond: Box::new(cond), then, els } } });
            }
            s => out.push(s),
        }
    }
    (out, tail)
}

fn fix_expr(e: &mut Expr, tail: bool) {
    match &mut e.kind {
        ExprKind::Unit | ExprKind::Int { .. } | ExprKind::Dec { .. } | ExprKind::Str { .. } | ExprKind::Bool { .. } | ExprKind::Var { .. } => {}
        ExprKind::Call { args, .. } | ExprKind::Spawn { args, .. } | ExprKind::List { items: args } | ExprKind::Dict { items: args } => args.iter_mut().for_each(|a| fix_expr(a, false)),
        ExprKind::Update { base, fields, .. } => {
            fix_expr(base, false);
            fields.iter_mut().for_each(|f| fix_expr(&mut f.value, false));
        }
        ExprKind::MethodCall { recv, args, .. } => {
            fix_expr(recv, false);
            args.iter_mut().for_each(|a| fix_expr(a, false));
        }
        ExprKind::Binary { left, right, .. } => {
            fix_expr(left, false);
            fix_expr(right, false);
        }
        ExprKind::If { cond, then, els } => {
            fix_expr(cond, false);
            fix_block(then, tail);
            fix_block(els, tail);
        }
        ExprKind::Match { scrutinee, arms } => {
            fix_expr(scrutinee, false);
            arms.iter_mut().for_each(|a| fix_expr(&mut a.body, false));
        }
        ExprKind::Try { operand } | ExprKind::Neg { operand } | ExprKind::Not { operand } | ExprKind::Field { operand, .. } => fix_expr(operand, false),
        ExprKind::Scope { body } | ExprKind::Block { body } => fix_block(body, false),
        ExprKind::With { lock, body, .. } => {
            fix_expr(lock, false);
            fix_block(body, false);
        }
    }
}

/// A test with `each` rows becomes one test per row; `setup` statements and the row's `let`s go first.
fn expand(t: &TestDecl, setup: Option<&Block>, teardown: Option<&Block>, target: Option<(&String, Pos)>) -> Vec<TestDecl> {
    let with = |name: String, row: Option<RowInfo>, lets: Vec<Stmt>| {
        let mut stmts: Vec<Stmt> = setup.map(|b| b.stmts.clone()).unwrap_or_default();
        stmts.extend(lets);
        if let Some(b) = teardown {
            stmts.push(Stmt::Defer { pos: b.pos, body: b.clone() });
        }
        stmts.extend(t.body.stmts.iter().cloned());
        TestDecl { name, func: t.func.clone(), each: None, row, target: target.map(|x| x.0.clone()).or_else(|| t.target.clone()), file: t.file.clone(), pos: t.pos, body: Block { stmts, ..t.body.clone() }, func_pos: t.func_pos, target_pos: target.map(|x| x.1).or(t.target_pos) }
    };
    match &t.each {
        None => vec![with(t.name.clone(), None, vec![])],
        Some(e) => e
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let lets = e.names.iter().zip(row).map(|(n, v)| Stmt::Let { name: n.clone(), pos: t.pos, mutable: false, ty: None, value: v.clone() }).collect();
                with(format!("{} [row {}]", t.name, i + 1), Some(RowInfo { index: i + 1, names: e.names.clone() }), lets)
            })
            .collect(),
    }
}
