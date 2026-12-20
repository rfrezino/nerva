//! The values come from `nerva-runtime`; this file adds what only the interpreter needs: its control flow.
pub use nerva_runtime::value::*;

#[derive(Debug)]
pub(crate) enum Ctl {
    Ret(Value), // early return from `?`
    Continue,   // `continue` and `break`: only a `for` consumes them (the parser keeps them inside one)
    Break,
    Fail(ErrorKind, String),
    Tail(String, Vec<Value>), // a call in tail position; only `call` consumes it
}

pub(crate) type R = Result<Value, Ctl>;

impl From<RtError> for Ctl {
    fn from(e: RtError) -> Ctl {
        Ctl::Fail(e.kind, e.message)
    }
}

impl From<Ctl> for RtError {
    fn from(c: Ctl) -> RtError {
        match c {
            Ctl::Fail(kind, message) => RtError { kind, message },
            _ => RtError::new(ErrorKind::Internal, "unexpected early return".into()),
        }
    }
}
