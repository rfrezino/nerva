use crate::ast::*;

pub fn lower(p: &Program) -> Program {
    let files = p
        .files
        .iter()
        .map(|f| {
            let mut items = vec![];
            for item in &f.items {
                if let Item::TestFor(t) = item {
                    items.extend(t.tests.iter().cloned().map(Item::Test));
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
                        Member::Fn(d) if c.satisfies.is_some() => fns.push(d.clone()),
                        Member::Fn(d) => items.push(Item::Fn(FnDecl { name: format!("{}.{}", c.name, d.name), ..d.clone() })),
                        Member::Test(t) => items.push(Item::Test(t.clone())),
                    }
                }
                if let (Some(contract), Some(contract_pos)) = (&c.satisfies, c.contract_pos) {
                    items.push(Item::Implementation(ImplDecl { name: c.name.clone(), pos: c.pos, contract: contract.clone(), contract_pos, fns }));
                }
            }
            SourceFile { name: f.name.clone(), items, external: f.external }
        })
        .collect();
    Program { files }
}
