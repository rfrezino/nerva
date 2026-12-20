//! The one callback traversal of the AST. Hooks fire in pre-order: a statement or expression hook runs before its children.
//! `if` visits cond, `branch(then)`, then, `branch(els)`, els; `match` visits the scrutinee, then `arm` and the body of each arm.
//! `Bind` args are walked. Every `ExprKind` is listed, so a new variant fails to compile here and nowhere else.
use crate::*;

pub trait Visit {
    fn func(&mut self, _: &FnDecl) {}
    fn stmt(&mut self, _: &Stmt) {}
    fn expr(&mut self, _: &Expr) {}
    /// An `if` block, before it is walked.
    fn branch(&mut self, _: &Block) {}
    /// A `match` arm, before its body is walked.
    fn arm(&mut self, _: &Arm) {}
    /// A class field, before its initialiser (if any) is walked by `walk_field`.
    fn field(&mut self, _: &FieldDecl) {}
}

/// Calls `field`, then walks the initialiser.
pub fn walk_field<V: Visit + ?Sized>(v: &mut V, f: &FieldDecl) {
    v.field(f);
    if let Some(e) = &f.init {
        walk_expr(v, e);
    }
}

/// Calls `func`, then walks the body. It does not check `foreign`: the caller decides which fns to walk.
pub fn walk_fn<V: Visit + ?Sized>(v: &mut V, f: &FnDecl) {
    v.func(f);
    walk_block(v, &f.body);
}

pub fn walk_block<V: Visit + ?Sized>(v: &mut V, b: &Block) {
    for s in &b.stmts {
        v.stmt(s);
        match s {
            Stmt::Let { value, .. } => walk_expr(v, value),
            Stmt::Expr { expr } | Stmt::Assert { expr, .. } => walk_expr(v, expr),
            Stmt::Assign { target, value, .. } => {
                walk_expr(v, target);
                walk_expr(v, value);
            }
            Stmt::Bind { args, .. } => args.iter().for_each(|a| walk_expr(v, a)),
            Stmt::For { iter, body, .. } => {
                walk_expr(v, iter);
                walk_block(v, body);
            }
            Stmt::Continue { .. } | Stmt::Break { .. } => {}
            Stmt::Defer { body, .. } => walk_block(v, body),
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    walk_expr(v, e);
                }
            }
            Stmt::When { cond, then, .. } => {
                walk_expr(v, cond);
                v.branch(then);
                walk_block(v, then);
            }
        }
    }
    if let Some(t) = &b.tail {
        walk_expr(v, t);
    }
}

pub fn walk_expr<V: Visit + ?Sized>(v: &mut V, e: &Expr) {
    v.expr(e);
    match &e.kind {
        ExprKind::Unit | ExprKind::Int { .. } | ExprKind::Dec { .. } | ExprKind::Str { .. } | ExprKind::Bool { .. } | ExprKind::Var { .. } => {}
        ExprKind::Call { args, .. } | ExprKind::Spawn { args, .. } | ExprKind::List { items: args } | ExprKind::Dict { items: args } => args.iter().for_each(|a| walk_expr(v, a)),
        ExprKind::Update { base, fields, .. } => {
            walk_expr(v, base);
            fields.iter().for_each(|f| walk_expr(v, &f.value));
        }
        ExprKind::MethodCall { recv, args, .. } => {
            walk_expr(v, recv);
            args.iter().for_each(|a| walk_expr(v, a));
        }
        ExprKind::Scope { body } | ExprKind::Block { body } => walk_block(v, body),
        ExprKind::With { lock, body, .. } => {
            walk_expr(v, lock);
            walk_block(v, body);
        }
        ExprKind::Binary { left, right, .. } => {
            walk_expr(v, left);
            walk_expr(v, right);
        }
        ExprKind::If { cond, then, els } => {
            walk_expr(v, cond);
            for b in [then, els] {
                v.branch(b);
                walk_block(v, b);
            }
        }
        ExprKind::Match { scrutinee, arms } => {
            walk_expr(v, scrutinee);
            for a in arms {
                v.arm(a);
                walk_expr(v, &a.body);
            }
        }
        ExprKind::Try { operand } | ExprKind::Neg { operand } | ExprKind::Not { operand } | ExprKind::Field { operand, .. } => walk_expr(v, operand),
    }
}

/// Built-ins that take a function name (`map(xs, Words.upper)`, `fold(xs, 0, Sum.add)`, `ListOps.find_by(xs, Task.id_of, 7)`), not a value.
pub const FN_ARG_BUILTINS: [&str; 22] = ["RouteOps.get", "RouteOps.post", "RouteOps.put", "RouteOps.patch", "RouteOps.delete", "RouteOps.on_error", "ListOps.try_fold", "ListOps.map_with", "ResultOps.map_err", "map", "filter", "all", "any", "fold", "ListOps.group_by", "ListOps.count_by", "ListOps.sort_by", "ListOps.sort_by_desc", "ListOps.find_by", "ListOps.filter_by", "ListOps.remove_by", "ListOps.replace_by"];

/// Position of the function-name argument: 1 for `map|filter|all|any`, 2 for `fold`; None for any other name.
pub fn fn_arg_index(name: &str) -> Option<usize> {
    match name {
        "fold" | "ListOps.try_fold" | "ListOps.map_with" => Some(2),
        n if FN_ARG_BUILTINS.contains(&n) => Some(1),
        _ => None,
    }
}

/// Built-ins whose handler argument is a function reference (`tcp_serve(port, Echo.reply, 0)`).
pub const SERVE_BUILTINS: [&str; 2] = ["tcp_serve", "http_serve"];

/// Position of the handler argument of `tcp_serve|http_serve(port, handler, limit)`: 1, only for a 3-argument call.
pub fn handler_arg_index(name: &str, argc: usize) -> Option<usize> {
    (SERVE_BUILTINS.contains(&name) && argc == 3).then_some(1)
}

/// The standard `Json.decode(raw, Card)` and `Json.decode_list(raw, Card)`: the second argument is a type name, not a value.
pub fn type_arg_index(name: &str) -> Option<usize> {
    matches!(name, "Json.decode" | "Json.decode_list").then_some(1)
}

/// Number of arguments such a call takes (the callback is last).
pub fn fn_arg_arity(name: &str) -> usize {
    match name {
        "ListOps.find_by" | "ListOps.filter_by" | "ListOps.remove_by" | "ListOps.replace_by" => 3,
        "RouteOps.get" | "RouteOps.post" | "RouteOps.put" | "RouteOps.patch" | "RouteOps.delete" => 5,
        _ => fn_arg_index(name).map_or(0, |i| i + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fn_arg_positions() {
        assert_eq!((fn_arg_index("map"), fn_arg_arity("map")), (Some(1), 2));
        assert_eq!((fn_arg_index("fold"), fn_arg_arity("fold")), (Some(2), 3));
        assert_eq!(fn_arg_index("count"), None);
        assert_eq!(handler_arg_index("tcp_serve", 3), Some(1));
        assert_eq!(handler_arg_index("http_serve", 2), None);
        assert_eq!(handler_arg_index("map", 3), None);
    }

    struct Log(Vec<String>);
    impl Visit for Log {
        fn func(&mut self, f: &FnDecl) {
            self.0.push(format!("fn {}", f.name));
        }
        fn stmt(&mut self, s: &Stmt) {
            self.0.push(match s {
                Stmt::Let { name, .. } => format!("let {name}"),
                Stmt::Expr { .. } => "expr-stmt".into(),
                Stmt::Assert { .. } => "assert".into(),
                Stmt::Bind { .. } => "bind".into(),
                Stmt::Assign { .. } => "assign".into(),
                Stmt::For { .. } => "for".into(),
                Stmt::Defer { .. } => "defer".into(),
                Stmt::Continue { .. } => "continue".into(),
                Stmt::Break { .. } => "break".into(),
                Stmt::Return { .. } => "return".into(),
                Stmt::When { .. } => "when".into(),
            });
        }
        fn expr(&mut self, e: &Expr) {
            self.0.push(match &e.kind {
                ExprKind::Call { callee, .. } => format!("call {callee}"),
                ExprKind::Spawn { callee, .. } => format!("spawn {callee}"),
                ExprKind::Update { ty, .. } => format!("update {ty}"),
                ExprKind::MethodCall { name, .. } => format!("method {name}"),
                ExprKind::Var { name } => format!("var {name}"),
                ExprKind::Int { value } => format!("int {value}"),
                ExprKind::If { .. } => "if".into(),
                ExprKind::Match { .. } => "match".into(),
                ExprKind::Scope { .. } => "scope".into(),
                ExprKind::Block { .. } => "block".into(),
                ExprKind::With { .. } => "with".into(),
                ExprKind::Binary { .. } => "binary".into(),
                ExprKind::Try { .. } => "try".into(),
                ExprKind::Neg { .. } => "neg".into(),
                ExprKind::Not { .. } => "not".into(),
                ExprKind::Field { name, .. } => format!("field {name}"),
                ExprKind::Str { .. } => "str".into(),
                ExprKind::List { .. } => "list".into(),
                ExprKind::Dict { .. } => "dict".into(),
                ExprKind::Bool { .. } => "bool".into(),
                ExprKind::Dec { .. } => "dec".into(),
                ExprKind::Unit => "unit".into(),
            });
        }
        fn branch(&mut self, _: &Block) {
            self.0.push("branch".into());
        }
        fn arm(&mut self, _: &Arm) {
            self.0.push("arm".into());
        }
    }

    fn events(src: &str) -> Vec<String> {
        let (toks, _) = nerva_lexer::lex("t.nrv", src);
        let items = crate::parse("t.nrv", toks).expect("parses");
        let mut log = Log(vec![]);
        for i in &items {
            if let Item::Fn(f) = i {
                walk_fn(&mut log, f);
            }
        }
        log.0
    }

    #[test]
    fn hook_order() {
        let got = events("fn f(m: integer) -> integer {\n let a = g(1)\n if a { h(2) } else { 3 }\n}");
        let want = ["fn f", "let a", "call g", "int 1", "if", "var a", "branch", "call h", "int 2", "branch", "int 3"];
        assert_eq!(got, want);
        let got = events("fn f(m: integer) -> integer { match m { 1 => 2, _ => -m } }");
        assert_eq!(got, ["fn f", "match", "var m", "arm", "int 2", "arm", "neg", "var m"]);
    }

    #[test]
    fn scope_with_for_and_assert() {
        let got = events("fn f(l: Mutex) -> integer {\n for x in xs() { assert x }\n scope { let t = spawn C.go(1) }\n with l { g().n }\n 0\n}");
        let want = [
            "fn f", "for", "call xs", "assert", "var x", "expr-stmt", "scope", "let t", "spawn C.go", "int 1", "expr-stmt", "with", "var l", "field n", "call g", "int 0",
        ];
        assert_eq!(got, want);
    }
}
