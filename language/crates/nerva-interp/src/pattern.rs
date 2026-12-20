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
            // a variant that carries several values: the bindings are a tuple matched field by field
            if let (Some(b), Value::Rec(r, f)) = (binding, v) {
                if let Pat::Tuple { items } = &**b {
                    return &**r == name.as_str() && f.len() == items.len() && items.iter().zip(f.iter()).all(|(p, (_, x))| pat_match(p, x, out));
                }
            }
            let inner = match (name.as_str(), v) {
                ("Some", Value::SomeV(x)) | ("Ok", Value::OkV(x)) | ("Err", Value::ErrV(x)) => Some(&**x),
                ("None", Value::NoneV) => None,
                // an enum variant is a `Rec`: no fields when bare, one field named "" when it carries a value
                (n, Value::Rec(r, f)) if n == &**r => f.first().map(|(_, x)| x),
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
