use crate::ast::*;

pub fn lower(p: &Program) -> Program {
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
                let mut fns = vec![];
                for m in &c.members {
                    let mut m = m.clone();
                    if let (Member::Fn(d), Some(lib)) = (&mut m, &c.lib) {
                        if let Some(fo) = d.foreign.as_mut().filter(|fo| fo.lib.is_none()) {
                            fo.lib = Some(lib.clone());
                        }
                    }
                    match &m {
                        Member::Fn(d) if !c.satisfies.is_empty() => fns.push(d.clone()),
                        Member::Fn(d) => items.push(Item::Fn(FnDecl { name: format!("{}.{}", c.name, d.name), class_pos: Some(c.pos), ..d.clone() })),
                        Member::Test(t) => items.push(Item::Test(t.clone())),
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
