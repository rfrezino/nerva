//! Core built-ins a generated program calls directly: `to_text`, `range`, `print`, field reads and the list functions that
//! take a function (`map`, `filter`, `all`, `any`, `fold`), as closures instead of function names.
use crate::prelude::*;

/// `to_text`, `range`, then the pure text/integer/list built-ins; `None` when `name` is none of them.
pub fn builtin(name: &str, a: &[Value]) -> Option<R> {
    match (name, a) {
        ("to_text", [Value::Int(n)]) => Some(Ok(Value::Str(n.to_string()))),
        ("to_text", _) => Some(Err(RtError::new(ErrorKind::Internal, "to_text needs an integer".into()))),
        ("range", [Value::Int(n)]) => Some(Ok(Value::list((0..*n).map(Value::Int).collect()))),
        ("count", [Value::List(l)]) => Some(Ok(Value::Int(l.len() as i64))),
        ("count", _) => Some(Err(RtError::new(ErrorKind::Internal, "count needs a list".into()))),
        ("range", _) => Some(Err(RtError::new(ErrorKind::Internal, "range needs an integer".into()))),
        _ => crate::text::pure(name, a),
    }
}

/// `print(text)` on a host: one line on standard output.
pub fn print(v: &Value) -> Value {
    if let Value::Str(s) = v {
        println!("{s}");
    }
    Value::Unit
}

/// `a.b`: a field of a record or an instance.
pub fn field(v: Value, field: &str) -> R {
    match v {
        Value::Rec(_, fs) => fs.into_iter().find(|(f, _)| f == field).map(|(_, x)| x).ok_or_else(|| RtError::new(ErrorKind::Internal, format!("no field `{field}`"))),
        Value::Obj(o) => o.get(field).ok_or_else(|| RtError::new(ErrorKind::Internal, format!("no field `{field}`"))),
        _ => Err(RtError::new(ErrorKind::Internal, format!("`{field}` on a non-record"))),
    }
}

/// `Rec(..base, f: v)`: a copy of a record with fields replaced.
pub fn update(base: Value, changes: Vec<(&str, Value)>) -> R {
    let Value::Rec(n, mut fs) = base else { return Err(RtError::new(ErrorKind::Internal, "a record update on a non-record".into())) };
    for (name, v) in changes {
        match fs.iter_mut().find(|(k, _)| k == name) {
            Some(slot) => slot.1 = v,
            None => return Err(RtError::new(ErrorKind::Internal, format!("no field `{name}`"))),
        }
    }
    Ok(Value::Rec(n, fs))
}

/// `Rec(a: x, b: y)` with the fields in declaration order.
pub fn record(name: &str, fields: Vec<(&str, Value)>) -> Value {
    Value::Rec(name.to_string(), fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn is_true(v: &Value) -> bool {
    matches!(v, Value::Bool(true))
}

fn items<'a>(v: &'a Value, what: &str) -> Result<&'a Arc<Vec<Value>>, RtError> {
    match v {
        Value::List(xs) => Ok(xs),
        _ => Err(RtError::new(ErrorKind::Internal, format!("{what} needs a list"))),
    }
}

pub fn map(xs: &Value, mut f: impl FnMut(Value) -> R) -> R {
    Ok(Value::list(items(xs, "map")?.iter().map(|x| f(x.clone())).collect::<Result<Vec<_>, _>>()?))
}

pub fn filter(xs: &Value, mut f: impl FnMut(Value) -> R) -> R {
    let mut out = vec![];
    for x in items(xs, "filter")?.iter() {
        if is_true(&f(x.clone())?) {
            out.push(x.clone());
        }
    }
    Ok(Value::list(out))
}

pub fn all(xs: &Value, mut f: impl FnMut(Value) -> R) -> R {
    for x in items(xs, "all")?.iter() {
        if f(x.clone())? == Value::Bool(false) {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

pub fn any(xs: &Value, mut f: impl FnMut(Value) -> R) -> R {
    for x in items(xs, "any")?.iter() {
        if is_true(&f(x.clone())?) {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}

pub fn fold(xs: &Value, init: Value, mut f: impl FnMut(Value, Value) -> R) -> R {
    items(xs, "fold")?.iter().try_fold(init, |acc, x| f(acc, x.clone()))
}

static UNIT: Value = Value::Unit;

/// The value inside `Some`, `Ok` or `Err` (callers test the variant first).
pub fn inner(v: &Value) -> &Value {
    match v {
        Value::SomeV(x) | Value::OkV(x) | Value::ErrV(x) => x,
        _ => &UNIT,
    }
}

/// True when `v` is the fieldless enum variant `name`.
pub fn is_variant(v: &Value, name: &str) -> bool {
    matches!(v, Value::Rec(n, f) if n == name && f.is_empty())
}

/// A fieldless enum variant as a value.
pub fn variant(name: &str) -> Value {
    Value::Rec(name.to_string(), vec![])
}

pub fn no_match() -> RtError {
    RtError::new(ErrorKind::NoMatch, "no match arm matched".into())
}
