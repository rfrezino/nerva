use crate::format::WIDTH;
use crate::helpers::*;
use nerva_lexer::Comment;
use nerva_parser::*;
use std::collections::VecDeque;

mod comments;
mod expr;
mod items;
mod stmt;

pub(crate) struct Printer {
    pub(crate) out: String,
    pub(crate) comments: VecDeque<Comment>,
    /// The class being printed: a function without `self` writes its own functions `self.f`.
    pub(crate) cur_class: String,
    /// The function being printed has no `self` parameter.
    pub(crate) static_fn: bool,
    /// The call or list being printed breaks after its opening bracket (see `args`).
    pub(crate) wrap: bool,
}

impl Printer {
    /// `Class.f` inside a function of `Class` that has no `self` prints as `self.f`, unless the call passes `self` (`Class.f(self, x)`).
    pub(crate) fn callee_text(&self, callee: &str, args: &[Expr]) -> String {
        let own = callee.strip_prefix(self.cur_class.as_str()).and_then(|r| r.strip_prefix('.')).filter(|r| !r.is_empty() && !r.contains('.'));
        let passes_self = args.first().is_some_and(|a| matches!(&a.kind, ExprKind::Var { name } if name == "self"));
        match own {
            Some(rest) if !self.cur_class.is_empty() && self.static_fn && !passes_self => format!("self.{rest}"),
            _ => callee.to_string(),
        }
    }
}
