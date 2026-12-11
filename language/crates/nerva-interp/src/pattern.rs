use crate::value::*;
use nerva_parser::*;

/// True when the pattern matches; the names it binds are appended to `out`.
pub(crate) fn pat_match(p: &Pat, v: &Value, out: &mut Vec<(String, Value)>) -> bool {
    match (p, v) {
        (Pat::Wild, _) => true,
        (Pat::Var { name, .. }, v) => {
            out.push((name.clone(), v.clone()));
            true
        }
        (Pat::Bool { value }, Value::Bool(b)) => value == b,
        (Pat::Int { value }, Value::Int(n)) => value == n,
        (Pat::Str { value }, Value::Str(s)) => value == s,
        (Pat::Ctor { name, binding, .. }, v) => {
            let inner = match (name.as_str(), v) {
                ("Some", Value::SomeV(x)) | ("Ok", Value::OkV(x)) | ("Err", Value::ErrV(x)) => Some(&**x),
                ("None", Value::NoneV) => None,
                // a fieldless enum variant is a `Rec` with no fields
                (n, Value::Rec(r, f)) if n == r && f.is_empty() => None,
                _ => return false,
            };
            match (binding, inner) {
                (Some(b), Some(x)) => pat_match(b, x, out),
                _ => true,
            }
        }
        _ => false,
    }
}
