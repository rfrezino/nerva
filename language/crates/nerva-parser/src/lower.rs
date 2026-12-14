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
                    items.extend(t.tests.iter().flat_map(|d| expand(d, t.setup.as_ref(), Some((&t.target, t.target_pos)))).map(Item::Test));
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
                    items.push(Item::Record(RecordDecl { name: c.name.clone(), pos: c.pos, fields: params, class: Some(fields), extends: c.extends.clone(), extends_pos: c.extends_pos }));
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
            SourceFile { name: f.name.clone(), items, external: f.external }
        })
        .collect();
    Program { files }
}

/// A test with `each` rows becomes one test per row; `setup` statements and the row's `let`s go first.
fn expand(t: &TestDecl, setup: Option<&Block>, target: Option<(&String, Pos)>) -> Vec<TestDecl> {
    let with = |name: String, row: Option<RowInfo>, lets: Vec<Stmt>| {
        let mut stmts: Vec<Stmt> = setup.map(|b| b.stmts.clone()).unwrap_or_default();
        stmts.extend(lets);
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
                let lets = e.names.iter().zip(row).map(|(n, v)| Stmt::Let { name: n.clone(), pos: t.pos, value: v.clone() }).collect();
                with(format!("{} [row {}]", t.name, i + 1), Some(RowInfo { index: i + 1, names: e.names.clone() }), lets)
            })
            .collect(),
    }
}
