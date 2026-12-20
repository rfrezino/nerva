use nerva_parser::*;

pub(crate) fn prec(e: &Expr) -> u8 {
    match &e.kind {
        ExprKind::Binary { op, .. } => match op {
            BinOp::Coalesce => 0,
            BinOp::Or => 1,
            BinOp::And => 2,
            BinOp::Add | BinOp::Sub => 4,
            BinOp::Mul => 5,
            _ => 3,
        },
        ExprKind::Neg { .. } | ExprKind::Not { .. } => 6,
        _ => 8,
    }
}

/// An `else` block that holds nothing but one `if` is written `else if`.
pub(crate) fn else_if(els: &Block) -> Option<&Expr> {
    match (&els.stmts[..], &els.tail) {
        ([], Some(t)) if matches!(t.kind, ExprKind::If { .. }) => Some(t),
        _ => None,
    }
}

pub(crate) fn op_str(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Gt => ">",
        BinOp::Le => "<=",
        BinOp::Ge => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::Coalesce => "??",
    }
}

pub(crate) fn ty(t: &TypeRef) -> String {
    if t.args.is_empty() { t.name.clone() } else { format!("{}<{}>", t.name, t.args.iter().map(ty).collect::<Vec<_>>().join(", ")) }
}

pub(crate) fn params(ps: &[Param]) -> String {
    ps.iter().map(|p| if p.name == "self" && p.ty.name == "Self" { "self".to_string() } else { format!("{}: {}", p.name, ty(&p.ty)) }).collect::<Vec<_>>().join(", ")
}

pub(crate) fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub(crate) fn pat(p: &Pat) -> String {
    match p {
        Pat::Wild => "_".into(),
        Pat::Bool { value } => value.to_string(),
        Pat::Int { value } => value.to_string(),
        Pat::Str { value } => quote(value),
        Pat::Ctor { name, binding: None, .. } => name.clone(),
        Pat::Var { name, .. } => name.clone(),
        Pat::Ctor { name, binding: Some(b), .. } => format!("{name}({})", pat(b)),
        Pat::Tuple { items } => items.iter().map(pat).collect::<Vec<_>>().join(", "),
    }
}

/// `name` followed by its type parameters, `first<T>` (RFC-059).
pub(crate) fn generic_name(name: &str, type_params: &[String]) -> String {
    if type_params.is_empty() { name.to_string() } else { format!("{name}<{}>", type_params.join(", ")) }
}

pub(crate) fn signature(kw: &str, name: &str, ps: &[Param], ret: &Option<TypeRef>, needs: &[Need]) -> String {
    let mut s = format!("{kw} {name}({})", params(ps));
    if let Some(r) = ret {
        s += &format!(" -> {}", ty(r));
    }
    if !needs.is_empty() {
        s += &format!(" needs {}", needs.iter().map(|n| n.name.as_str()).collect::<Vec<_>>().join(", "));
    }
    s
}
