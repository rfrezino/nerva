use crate::ast::*;

/// One-line source form of an expression, for failure messages. Long forms (`if`, `match`, `scope`, `with`)
/// are abbreviated to `...` rather than reprinted.
pub fn render_expr(e: &Expr) -> String {
    let list = |xs: &[Expr]| xs.iter().map(render_expr).collect::<Vec<_>>().join(", ");
    match &e.kind {
        ExprKind::Unit => "()".into(),
        ExprKind::Int { value } => value.to_string(),
        ExprKind::Dec { value } => value.clone(),
        ExprKind::Str { value } => quote(value),
        ExprKind::Bool { value } => value.to_string(),
        ExprKind::Var { name } => name.clone(),
        ExprKind::Call { callee, args, .. } => format!("{callee}({})", list(args)),
        ExprKind::Update { ty, base, fields, .. } => format!("{ty}(..{}{})", render_expr(base), fields.iter().map(|f| format!(", {}: {}", f.name, render_expr(&f.value))).collect::<String>()),
        ExprKind::List { items } => format!("[{}]", list(items)),
        ExprKind::Dict { items } => format!("{{{}}}", items.chunks(2).map(|kv| format!("{}: {}", render_expr(&kv[0]), render_expr(&kv[1]))).collect::<Vec<_>>().join(", ")),
        ExprKind::MethodCall { recv, name, args, .. } => format!("{}.{name}({})", render_expr(recv), list(args)),
        ExprKind::Spawn { callee, args, .. } => format!("spawn {callee}({})", list(args)),
        ExprKind::Binary { op, left, right } => format!("{} {} {}", render_expr(left), op_text(*op), render_expr(right)),
        ExprKind::Field { operand, name, .. } => format!("{}.{name}", render_expr(operand)),
        ExprKind::Neg { operand } => format!("-{}", render_expr(operand)),
        ExprKind::Not { operand } => format!("!{}", render_expr(operand)),
        ExprKind::Try { operand } => format!("{}?", render_expr(operand)),
        ExprKind::If { cond, .. } => format!("if {} {{ ... }}", render_expr(cond)),
        ExprKind::Match { scrutinee, .. } => format!("match {} {{ ... }}", render_expr(scrutinee)),
        ExprKind::Scope { .. } => "scope { ... }".into(),
        ExprKind::Block { .. } => "{ ... }".into(),
        ExprKind::With { lock, .. } => format!("with {} {{ ... }}", render_expr(lock)),
    }
}

pub fn op_text(op: BinOp) -> &'static str {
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

pub fn quote(s: &str) -> String {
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
