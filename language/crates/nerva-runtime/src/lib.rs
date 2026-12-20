//! The Nerva runtime: `Value`, `Key` and the primitives that need no interpreter state (RFC-014, transpile to Rust).
//!
//! Choices made while moving the code out of `nerva-interp`:
//! - `ObjRef`, `LockRef`, `RwLockRef` and `TaskRef` are self-contained (an `Arc` and a lock or thread handle), so they live here.
//! - A primitive returns `Result<Value, RtError>`; the interpreter turns an `RtError` into its own `Ctl::Fail` in one place.
//! - Primitives that read interpreter state (capabilities, bindings, the program) stay in `nerva-interp`: files, network,
//!   process, clock, tokens, typed JSON (`to_json`, `from_json`) and the higher-order list functions.
pub mod bytes;
pub mod chars;
pub mod collections;
pub mod config;
pub mod core;
pub mod csv;
pub mod datetime;
pub mod durations;
pub mod encoding;
pub mod errorops;
pub mod ffi;
pub mod fmtops;
pub mod hashops;
pub mod hof;
pub mod host;
pub mod jsonlines;
pub mod jsonops;
pub mod jsonpath;
pub mod jsontypes;
pub mod jsonval;
pub mod net;
pub mod numops;
pub mod ops;
pub mod regexops;
pub mod router;
pub mod s3;
pub mod task;
pub mod text;
pub mod url;
pub mod value;
pub mod zones;

pub use value::*;

/// A decimal with trailing zeros stripped.
pub fn dec_norm(mut m: i128, mut s: u32) -> Value {
    while s > 0 && m % 10 == 0 {
        m /= 10;
        s -= 1;
    }
    Value::Dec(m, s)
}

/// Brings two decimals to the same number of places; None on overflow.
pub fn dec_align(a: (i128, u32), b: (i128, u32)) -> Option<(i128, i128, u32)> {
    let s = a.1.max(b.1);
    Some((a.0.checked_mul(10i128.checked_pow(s - a.1)?)?, b.0.checked_mul(10i128.checked_pow(s - b.1)?)?, s))
}

/// Orders two decimals of any scale; None when aligning them would overflow.
pub fn dec_cmp(a: (i128, u32), b: (i128, u32)) -> Option<std::cmp::Ordering> {
    dec_align(a, b).map(|(x, y, _)| x.cmp(&y))
}

/// `a + b` for decimals; None on overflow.
pub fn dec_add(a: (i128, u32), b: (i128, u32)) -> Option<Value> {
    let (x, y, s) = dec_align(a, b)?;
    Some(dec_norm(x.checked_add(y)?, s))
}

pub(crate) mod prelude {
    pub use crate::value::*;
    pub use crate::{dec_add, dec_cmp, dec_norm};
    pub use crate::R;
    pub use std::sync::Arc;
}

pub type R = Result<Value, RtError>;
