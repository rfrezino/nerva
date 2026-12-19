//! Canonical formatter (RFC-021, RFC-023): prints the AST back out, deterministically.
//! Layout, plus one reorder: the functions of a class are put in the RFC-035 order. shortcut: a trailing comment moves onto its own
//! line above the next node; lines are not wrapped (only the one-line block form checks the width).
mod format;
mod helpers;
mod order;
mod printer;
mod scope;
#[cfg(test)]
mod tests;

pub use format::{format, format_items, shape};
pub use scope::comment_scope;
