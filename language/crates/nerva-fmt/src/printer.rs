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
}
