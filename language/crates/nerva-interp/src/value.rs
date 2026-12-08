use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Str(String),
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
    Fail(String),
    Tail(String, Vec<Value>), // a call in tail position; only `call` consumes it
}
pub(crate) type R = Result<Value, Ctl>;

impl Value {
    pub(crate) fn list(items: Vec<Value>) -> Value {
        Value::List(Arc::new(items))
    }
}
