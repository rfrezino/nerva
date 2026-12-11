use nerva_parser::*;

/// The one canonical order of class members (RFC-035 D9): functions public, protected, private, by name inside a
/// group, then `test` members in source order. Phase 2 puts fields first, in declaration order, at the top of the key.
/// In a usecase or host the public `run` comes before the other functions (RFC-038).
pub(crate) fn class_member_order(members: &[Member], kind: DeclKind) -> Vec<usize> {
    let key = |m: &Member| match m {
        Member::Field(_) => (0u8, 0u8, 0, String::new()),
        Member::Fn(f) => (1, (matches!(kind, DeclKind::Usecase | DeclKind::Host) && f.visibility.is_public() && f.name == "run") as u8 ^ 1, f.visibility as u8, f.name.clone()),
        Member::Test(_) => (2, 0, 0, String::new()),
    };
    let mut idx: Vec<usize> = (0..members.len()).collect();
    idx.sort_by_key(|&i| key(&members[i]));
    idx
}

/// Items with every class's members in canonical order, so `shape` ignores member order.
pub(crate) fn canonical(items: &[Item]) -> Vec<Item> {
    items
        .iter()
        .cloned()
        .map(|mut i| {
            if let Item::Class(c) = &mut i {
                let order = class_member_order(&c.members, c.kind);
                c.members = order.into_iter().map(|k| c.members[k].clone()).collect();
            }
            i
        })
        .collect()
}
