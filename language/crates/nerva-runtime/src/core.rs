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
        ("mutex", []) => Some(Ok(crate::task::mutex())),
        ("rwlock", []) => Some(Ok(crate::task::rwlock())),
        ("join", [Value::Task(t)]) => Some(crate::task::join(t)),
        ("join", _) => Some(Err(RtError::new(ErrorKind::Internal, "join needs a task".into()))),
        ("to_decimal", [Value::Int(n)]) => Some(Ok(Value::Dec(*n as i128, 0))),
        ("to_decimal", _) => Some(Err(RtError::new(ErrorKind::Internal, "to_decimal needs an integer".into()))),
        ("decimal_to_text", [Value::Dec(m, s)]) => {
            let digits = format!("{:0>width$}", m.unsigned_abs(), width = *s as usize + 1);
            let (int, frac) = digits.split_at(digits.len() - *s as usize);
            let sign = if *m < 0 { "-" } else { "" };
            Some(Ok(Value::Str(if *s == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") })))
        }
        ("decimal_to_text", _) => Some(Err(RtError::new(ErrorKind::Internal, "decimal_to_text needs a decimal".into()))),
        ("to_integer", [Value::Str(t)]) => Some(Ok(t.parse::<i64>().map_or(Value::NoneV, |n| Value::SomeV(Box::new(Value::Int(n)))))),
        ("to_integer", _) => Some(Err(RtError::new(ErrorKind::Internal, "to_integer needs text".into()))),
        ("contains", [Value::List(l), x]) => Some(Ok(Value::Bool(l.contains(x)))),
        ("contains", _) => Some(Err(RtError::new(ErrorKind::Internal, "contains needs a list".into()))),
        ("std_starts_with", [Value::Str(t), Value::Str(p)]) => Some(Ok(Value::Bool(t.starts_with(p.as_str())))),
        ("std_starts_with", _) => Some(Err(RtError::new(ErrorKind::Internal, "starts_with needs text".into()))),
        ("std_remove_prefix", [Value::Str(t), Value::Str(p)]) => Some(Ok(Value::Str(t.strip_prefix(p.as_str()).unwrap_or(t).to_string()))),
        ("std_remove_prefix", _) => Some(Err(RtError::new(ErrorKind::Internal, "strip_prefix needs text".into()))),
        ("std_split_text", [Value::Str(_), Value::Str(sep)]) if sep.is_empty() => Some(Err(RtError::new(ErrorKind::Internal, "split_text needs a non-empty separator".into()))),
        ("std_split_text", [Value::Str(t), Value::Str(sep)]) => Some(Ok(Value::list(t.split(sep.as_str()).map(|w| Value::Str(w.into())).collect()))),
        ("std_split_text", _) => Some(Err(RtError::new(ErrorKind::Internal, "split_text needs text and a separator".into()))),
        ("std_join_text", [Value::List(l), Value::Str(sep)]) => {
            // an absent value (SQL NULL) is shown as `NULL`
            let parts: Vec<String> = l
                .iter()
                .map(|v| match v {
                    Value::Str(s) => s.clone(),
                    Value::SomeV(x) => if let Value::Str(s) = &**x { s.clone() } else { String::new() },
                    Value::NoneV => "NULL".into(),
                    _ => String::new(),
                })
                .collect();
            Some(Ok(Value::Str(parts.join(sep))))
        }
        ("std_join_text", _) => Some(Err(RtError::new(ErrorKind::Internal, "join_text needs a list and text".into()))),
        ("std_list_get_or", [Value::List(xs), Value::Int(i), d]) => Some(Ok(usize::try_from(*i).ok().and_then(|i| xs.get(i)).cloned().unwrap_or_else(|| d.clone()))),
        ("std_list_get_or", _) => Some(Err(RtError::new(ErrorKind::Internal, "get_or needs a list and an index".into()))),
        ("sql_text", [Value::Str(t)]) => Some(Ok(Value::Str(sql_quote(t)))),
        ("sql_text", _) => Some(Err(RtError::new(ErrorKind::Internal, "sql_text needs text".into()))),
        ("column", [Value::List(l), Value::Int(i)]) => Some(Ok(Value::Str(match l.get(*i as usize) {
            Some(Value::Str(s)) => s.clone(),
            Some(Value::SomeV(x)) => if let Value::Str(s) = &**x { s.clone() } else { String::new() },
            _ => String::new(),
        }))),
        ("column", _) => Some(Err(RtError::new(ErrorKind::Internal, "column needs a list and an integer".into()))),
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
        Value::Rec(_, fs) => fs.iter().find(|(f, _)| &**f == field).map(|(_, x)| x.clone()).ok_or_else(|| RtError::new(ErrorKind::Internal, format!("no field `{field}`"))),
        Value::Obj(o) => o.get(field).ok_or_else(|| RtError::new(ErrorKind::Internal, format!("no field `{field}`"))),
        _ => Err(RtError::new(ErrorKind::Internal, format!("`{field}` on a non-record"))),
    }
}

/// `field` through a reference: clones the field, not the record.
pub fn fieldr(v: &Value, field: &str) -> R {
    match v {
        Value::Rec(_, fs) => fs.iter().find(|(f, _)| &**f == field).map(|(_, x)| x.clone()).ok_or_else(|| RtError::new(ErrorKind::Internal, format!("no field `{field}`"))),
        Value::Obj(o) => o.get(field).ok_or_else(|| RtError::new(ErrorKind::Internal, format!("no field `{field}`"))),
        _ => Err(RtError::new(ErrorKind::Internal, format!("`{field}` on a non-record"))),
    }
}

/// `Rec(..base, f: v)`: a copy of a record with fields replaced.
pub fn update(base: Value, changes: Vec<(&str, Value)>) -> R {
    let Value::Rec(n, mut fs) = base else { return Err(RtError::new(ErrorKind::Internal, "a record update on a non-record".into())) };
    // a copy only when the record is shared: an update of the last reference changes it in place
    let fields = Arc::make_mut(&mut fs);
    for (name, v) in changes {
        match fields.iter_mut().find(|(k, _)| &**k == name) {
            Some(slot) => slot.1 = v,
            None => return Err(RtError::new(ErrorKind::Internal, format!("no field `{name}`"))),
        }
    }
    Ok(Value::Rec(n, fs))
}

/// `Rec(a: x, b: y)` with the fields in declaration order.
pub fn record(name: &str, fields: Vec<(&str, Value)>) -> Value {
    Value::Rec(name.into(), Arc::new(fields.into_iter().map(|(k, v)| (k.into(), v)).collect()))
}

/// The `i64` inside an `integer` value (typed integer functions, see `nerva-codegen`).
#[inline]
pub fn int_of(v: &Value) -> Result<i64, RtError> {
    match v {
        Value::Int(n) => Ok(*n),
        _ => Err(RtError::new(ErrorKind::Internal, "an integer was expected".into())),
    }
}

#[inline]
pub fn iadd(a: i64, b: i64) -> Result<i64, RtError> {
    a.checked_add(b).ok_or_else(|| RtError::new(ErrorKind::Overflow, "integer overflow".into()))
}

#[inline]
pub fn isub(a: i64, b: i64) -> Result<i64, RtError> {
    a.checked_sub(b).ok_or_else(|| RtError::new(ErrorKind::Overflow, "integer overflow".into()))
}

#[inline]
pub fn imul(a: i64, b: i64) -> Result<i64, RtError> {
    a.checked_mul(b).ok_or_else(|| RtError::new(ErrorKind::Overflow, "integer overflow".into()))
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
        Value::Rec(_, f) if f.len() == 1 && f[0].0.is_empty() => &f[0].1,
        _ => &UNIT,
    }
}

/// True when `v` is the enum variant `name` (bare or carrying a value).
pub fn is_variant(v: &Value, name: &str) -> bool {
    matches!(v, Value::Rec(n, _) if &**n == name)
}

/// A variant that carries values: `Truncated(7)`, `Range(1, 5)`. One value is a field named "", several are named "0", "1", ....
pub fn variant_with(name: &str, mut values: Vec<Value>) -> Value {
    if values.len() == 1 {
        return Value::rec(name, vec![(String::new(), values.remove(0))]);
    }
    Value::rec(name, values.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect())
}

/// The `i`th value of a variant that carries several.
pub fn nth(v: &Value, i: usize) -> &Value {
    match v {
        Value::Rec(_, f) => f.get(i).map_or(&UNIT, |(_, x)| x),
        _ => &UNIT,
    }
}

/// A fieldless enum variant as a value.
pub fn variant(name: &str) -> Value {
    Value::rec(name, vec![])
}

pub fn no_match() -> RtError {
    RtError::new(ErrorKind::NoMatch, "no match arm matched".into())
}

/// Unary minus on an integer or a decimal.
pub fn neg(v: Value) -> R {
    match v {
        Value::Int(n) => n.checked_neg().map(Value::Int).ok_or_else(|| RtError::new(ErrorKind::Overflow, "integer overflow".into())),
        Value::Dec(m, s) => Ok(Value::Dec(-m, s)),
        _ => Err(RtError::new(ErrorKind::Internal, "cannot negate".into())),
    }
}

/// A decimal literal such as `12.50`.
pub fn dec(lit: &str) -> R {
    let (whole, frac) = lit.split_once('.').unwrap_or((lit, ""));
    let m: i128 = format!("{whole}{frac}").parse().map_err(|_| RtError::new(ErrorKind::Internal, "decimal literal too large".into()))?;
    Ok(dec_norm(m, frac.len() as u32))
}

/// A dictionary literal from its key and value pairs.
pub fn dict(items: Vec<(Value, Value)>) -> R {
    let mut m = im::OrdMap::new();
    for (k, v) in items {
        let key = Key::of(&k).ok_or_else(|| RtError::new(ErrorKind::Internal, "a dictionary key is an integer, text, bool, a record of those or an enum variant".into()))?;
        m.insert(key, v);
    }
    Ok(Value::Map(m))
}

/// A new instance of a class with fields: a shared reference (RFC-035).
pub fn object(class: &str, fields: Vec<(&str, Value)>) -> Value {
    Value::Obj(ObjRef(Arc::new(ObjData { class: class.to_string(), fields: std::sync::Mutex::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) })))
}

/// The class of an instance, to pick the method a call runs.
pub fn class_of(v: &Value) -> Result<String, RtError> {
    match v {
        Value::Obj(o) => Ok(o.0.class.clone()),
        _ => Err(RtError::new(ErrorKind::Internal, "a method call on a non-instance".into())),
    }
}

/// `obj.field = value`.
pub fn assign(recv: Value, field: &str, value: Value) -> Result<(), RtError> {
    match recv {
        Value::Obj(o) if o.set(field, value) => Ok(()),
        _ => Err(RtError::new(ErrorKind::Internal, format!("cannot assign `{field}`"))),
    }
}

/// An integer argument.
pub fn int(v: &Value) -> Result<i64, RtError> {
    match v {
        Value::Int(n) => Ok(*n),
        _ => Err(RtError::new(ErrorKind::Internal, "an integer was expected".into())),
    }
}

/// A MySQL string literal: quotes the text and escapes what ends or alters a literal.
/// Shortcut: correct for utf8/utf8mb4 connections, not for multibyte charsets that reuse the backslash byte (GBK, SJIS).
pub fn sql_quote(t: &str) -> String {
    let mut out = String::from("'");
    for c in t.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\\""),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\x1a' => out.push_str("\\Z"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// What a function body in tail form gives back: its value, or the next call (a tail call runs without growing the stack).
pub enum Step {
    Done(Value),
    Tail(fn(Vec<Value>) -> Result<Step, RtError>, Vec<Value>),
}

/// Runs `f(args)`, then each tail call it asks for, until a body is done.
pub fn trampoline(mut f: fn(Vec<Value>) -> Result<Step, RtError>, mut args: Vec<Value>) -> R {
    loop {
        match f(args)? {
            Step::Done(v) => return Ok(v),
            Step::Tail(g, a) => {
                f = g;
                args = a;
            }
        }
    }
}
