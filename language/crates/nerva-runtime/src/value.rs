use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Str(String),
    Secret(Secret), // a config secret: never shown, only `reveal` yields the text
    Bool(bool),
    Dec(i128, u32), // mantissa and decimal places, trailing zeros stripped
    /// A record or an enum variant: the type name and the fields are shared, so a clone is two reference-count bumps.
    Rec(Arc<str>, Arc<Vec<(Arc<str>, Value)>>),
    /// An instance of a class with fields: a shared reference, so every alias sees an assignment (RFC-035 D2.3).
    Obj(ObjRef),
    List(Arc<Vec<Value>>), // shared, so passing or reading a list is cheap; build with `Value::list`
    Unit,
    SomeV(Box<Value>),
    NoneV,
    OkV(Box<Value>),
    ErrV(Box<Value>),
    Lock(LockRef),
    RwLock(RwLockRef),
    Task(TaskRef),
    /// `Map<K, V>` and `Set<T>` (RFC-043): immutable, ordered by key; a change shares the unchanged part (persistent trees), so it is O(log n).
    Map(im::OrdMap<Key, Value>),
    Set(im::OrdSet<Key>),
    /// `bytes` (RFC-058): an immutable sequence of octets, shared like a list.
    Bytes(Arc<Vec<u8>>),
}

impl Value {
    /// A record or variant from plain strings.
    pub fn rec(name: &str, fields: Vec<(String, Value)>) -> Value {
        Value::Rec(name.into(), Arc::new(fields.into_iter().map(|(k, v)| (k.into(), v)).collect()))
    }
}

/// A key of a `Map` or an item of a `Set`: integer, text, bool, a fieldless enum variant (by name), or a record whose
/// fields are all keys (ordered by field, in declaration order). A newtype is transparent, so it keys as its inner type.
/// Order is by variant of `Key`, then value; one map holds one key type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Bool(bool),
    Int(i64),
    Str(String),
    Variant(String),
    Rec(String, Vec<(String, Key)>),
}

impl Key {
    pub fn of(v: &Value) -> Option<Key> {
        Some(match v {
            Value::Int(n) => Key::Int(*n),
            Value::Str(s) => Key::Str(s.clone()),
            Value::Bool(b) => Key::Bool(*b),
            Value::Rec(n, f) if f.is_empty() => Key::Variant(n.to_string()),
            Value::Rec(n, f) => Key::Rec(n.to_string(), f.iter().map(|(k, x)| Key::of(x).map(|x| (k.to_string(), x))).collect::<Option<Vec<_>>>()?),
            _ => return None,
        })
    }
    pub fn value(&self) -> Value {
        match self {
            Key::Int(n) => Value::Int(*n),
            Key::Str(s) => Value::Str(s.clone()),
            Key::Bool(b) => Value::Bool(*b),
            Key::Variant(n) => Value::rec(n, vec![]),
            Key::Rec(n, f) => Value::rec(n, f.iter().map(|(k, x)| (k.clone(), x.value())).collect()),
        }
    }
}

/// The text of a config secret. `Debug` prints `<secret>` and there is no `Display`, so no `{:?}` or `{}` of a
/// value can leak it; `reveal` is the only way out.
#[derive(Clone, PartialEq)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Self {
        Secret(s.into())
    }
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<secret>")
    }
}

/// Slots in declaration order. `Debug` prints the class only (an instance can reach itself).
pub struct ObjData {
    pub class: String,
    pub fields: Mutex<Vec<(String, Value)>>,
}

/// Two instances are equal only when they are the same object.
#[derive(Clone)]
pub struct ObjRef(pub Arc<ObjData>);
impl PartialEq for ObjRef {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}
impl std::fmt::Debug for ObjRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{}>", self.0.class)
    }
}

impl ObjRef {
    pub fn get(&self, field: &str) -> Option<Value> {
        self.0.fields.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(f, _)| f == field).map(|(_, v)| v.clone())
    }
    pub fn set(&self, field: &str, v: Value) -> bool {
        match self.0.fields.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|(f, _)| f == field) {
            Some(slot) => {
                slot.1 = v;
                true
            }
            None => false,
        }
    }
}

/// A lock shared between tasks (`mutex()`); two handles are equal when they are the same lock.
#[derive(Clone, Debug)]
pub struct LockRef(pub Arc<Mutex<()>>);
impl PartialEq for LockRef {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

/// A read/write lock shared between tasks (`rwlock()`): any number of readers, or one writer.
#[derive(Clone, Debug)]
pub struct RwLockRef(pub Arc<RwLock<()>>);
impl PartialEq for RwLockRef {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

/// The handle of a spawned task. The thread is taken out when it is joined, by `join` or by its `scope`.
#[derive(Clone, Debug)]
pub struct TaskRef(pub Arc<Mutex<Option<JoinHandle<Result<Value, RtError>>>>>);
impl PartialEq for TaskRef {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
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

/// A failure a runtime primitive reports: the kind (`runtime error[<kind>]`) and a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtError {
    pub kind: ErrorKind,
    pub message: String,
}

impl RtError {
    pub fn new(kind: ErrorKind, message: String) -> Self {
        RtError { kind, message }
    }
}

impl Value {
    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Arc::new(items))
    }
}

/// Text as a Nerva string literal.
pub fn quote_text(s: &str) -> String {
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

/// A value as Nerva source would write it, for failure messages.
pub fn show(v: &Value) -> String {
    show_at(v, 0)
}

/// Instances nest at most this deep when shown, so a cycle (`a.next = a`) prints and ends.
const SHOW_DEPTH: usize = 4;

fn show_at(v: &Value, depth: usize) -> String {
    let show = |x: &Value| show_at(x, depth + 1);
    let many = |xs: &[Value]| xs.iter().map(show).collect::<Vec<_>>().join(", ");
    match v {
        Value::Int(n) => n.to_string(),
        Value::Str(s) => quote_text(s),
        Value::Secret(_) => "<secret>".into(),
        Value::Bool(b) => b.to_string(),
        Value::Dec(m, s) => {
            let digits = format!("{:0>width$}", m.unsigned_abs(), width = *s as usize + 1);
            let (int, frac) = digits.split_at(digits.len() - *s as usize);
            let sign = if *m < 0 { "-" } else { "" };
            if *s == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") }
        }
        Value::Rec(n, fs) if fs.len() == 1 && fs[0].0.is_empty() => format!("{n}({})", show(&fs[0].1)),
        Value::Rec(n, fs) if fs.len() > 1 && &*fs[0].0 == "0" => format!("{n}({})", fs.iter().map(|(_, x)| show(x)).collect::<Vec<_>>().join(", ")),
        Value::Rec(n, fs) => format!("{n}({})", fs.iter().map(|(k, x)| format!("{k}: {}", show(x))).collect::<Vec<_>>().join(", ")),
        Value::Obj(o) if depth >= SHOW_DEPTH => format!("{}(..)", o.0.class),
        Value::Obj(o) => {
            // copy the slots out first: the lock is not reentrant and an instance may hold itself
            let slots = o.0.fields.lock().unwrap_or_else(|e| e.into_inner()).clone();
            format!("{}({})", o.0.class, slots.iter().map(|(k, x)| format!("{k}: {}", show(x))).collect::<Vec<_>>().join(", "))
        }
        Value::List(xs) => format!("[{}]", many(xs)),
        Value::Unit => "()".into(),
        Value::SomeV(x) => format!("Some({})", show(x)),
        Value::NoneV => "None".into(),
        Value::OkV(x) => format!("Ok({})", show(x)),
        Value::ErrV(x) => format!("Err({})", show(x)),
        Value::Lock(_) | Value::RwLock(_) => "<lock>".into(),
        Value::Task(_) => "<task>".into(),
        Value::Map(m) => format!("Map({})", m.iter().map(|(k, x)| format!("{}: {}", show(&k.value()), show(x))).collect::<Vec<_>>().join(", ")),
        Value::Bytes(b) => format!("Bytes({})", hex::encode(b.as_slice())),
        Value::Set(s) => format!("Set({})", s.iter().map(|k| show(&k.value())).collect::<Vec<_>>().join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cycle_of_instances_shows_and_ends() {
        let a = ObjRef(Arc::new(ObjData { class: "Node".into(), fields: Mutex::new(vec![("next".into(), Value::Unit)]) }));
        a.set("next", Value::Obj(a.clone()));
        let text = show(&Value::Obj(a.clone()));
        assert_eq!(text, "Node(next: Node(next: Node(next: Node(next: Node(..)))))");
        assert_eq!(Value::Obj(a.clone()), Value::Obj(a));
    }
}
