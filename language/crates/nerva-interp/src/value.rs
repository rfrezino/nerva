use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Str(String),
    Secret(Secret), // a config secret: never shown, only `reveal` yields the text
    Bool(bool),
    Dec(i128, u32), // mantissa and decimal places, trailing zeros stripped
    Rec(String, Vec<(String, Value)>),
    List(Arc<Vec<Value>>), // shared, so passing or reading a list is cheap; build with `Value::list`
    Unit,
    SomeV(Box<Value>),
    NoneV,
    OkV(Box<Value>),
    ErrV(Box<Value>),
    Lock(LockRef),
    RwLock(RwLockRef),
    Task(TaskRef),
}

/// The text of a config secret. `Debug` prints `<secret>` and there is no `Display`, so no `{:?}` or `{}` of a
/// value can leak it; `reveal` is the only way out.
#[derive(Clone, PartialEq)]
pub struct Secret(String);

impl Secret {
    pub(crate) fn new(s: impl Into<String>) -> Self {
        Secret(s.into())
    }
    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<secret>")
    }
}

/// A lock shared between tasks (`mutex()`); two handles are equal when they are the same lock.
#[derive(Clone, Debug)]
pub struct LockRef(pub(crate) Arc<Mutex<()>>);
impl PartialEq for LockRef {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

/// A read/write lock shared between tasks (`rwlock()`): any number of readers, or one writer.
#[derive(Clone, Debug)]
pub struct RwLockRef(pub(crate) Arc<RwLock<()>>);
impl PartialEq for RwLockRef {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

/// The handle of a spawned task. The thread is taken out when it is joined, by `join` or by its `scope`.
#[derive(Clone, Debug)]
pub struct TaskRef(pub(crate) Arc<Mutex<Option<JoinHandle<R>>>>);
impl PartialEq for TaskRef {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

#[derive(Debug)]
pub(crate) enum Ctl {
    Ret(Value), // early return from `?`
    Fail(ErrorKind, String),
    Tail(String, Vec<Value>), // a call in tail position; only `call` consumes it
}
/// What went wrong at run time, for `runtime error[<kind>]` and `failure.kind`; defensive checks are `Internal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Overflow,
    NoMatch,
    StackOverflow,
    Config,
    Capability,
    Io,
    Task,
    Internal,
}

impl ErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::Overflow => "overflow",
            ErrorKind::NoMatch => "no_match",
            ErrorKind::StackOverflow => "stack_overflow",
            ErrorKind::Config => "config",
            ErrorKind::Capability => "capability",
            ErrorKind::Io => "io",
            ErrorKind::Task => "task",
            ErrorKind::Internal => "internal",
        }
    }
}

pub(crate) type R = Result<Value, Ctl>;

impl Value {
    pub(crate) fn list(items: Vec<Value>) -> Value {
        Value::List(Arc::new(items))
    }
}

/// A value as Nerva source would write it, for failure messages.
pub(crate) fn show(v: &Value) -> String {
    let many = |xs: &[Value]| xs.iter().map(show).collect::<Vec<_>>().join(", ");
    match v {
        Value::Int(n) => n.to_string(),
        Value::Str(s) => nerva_parser::quote_text(s),
        Value::Secret(_) => "<secret>".into(),
        Value::Bool(b) => b.to_string(),
        Value::Dec(m, s) => {
            let digits = format!("{:0>width$}", m.unsigned_abs(), width = *s as usize + 1);
            let (int, frac) = digits.split_at(digits.len() - *s as usize);
            let sign = if *m < 0 { "-" } else { "" };
            if *s == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") }
        }
        Value::Rec(n, fs) => format!("{n}({})", fs.iter().map(|(k, x)| format!("{k}: {}", show(x))).collect::<Vec<_>>().join(", ")),
        Value::List(xs) => format!("[{}]", many(xs)),
        Value::Unit => "()".into(),
        Value::SomeV(x) => format!("Some({})", show(x)),
        Value::NoneV => "None".into(),
        Value::OkV(x) => format!("Ok({})", show(x)),
        Value::ErrV(x) => format!("Err({})", show(x)),
        Value::Lock(_) | Value::RwLock(_) => "<lock>".into(),
        Value::Task(_) => "<task>".into(),
    }
}
