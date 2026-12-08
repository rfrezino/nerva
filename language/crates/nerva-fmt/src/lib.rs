//! Canonical formatter (RFC-021, RFC-023): prints the AST back out, deterministically.
//! Layout only: declarations are never reordered. shortcut: a trailing comment moves onto its own
//! line above the next node; lines are not wrapped (only the one-line block form checks the width).
mod format;
mod helpers;
mod printer;
#[cfg(test)]
mod tests;

pub use format::{format, shape};
