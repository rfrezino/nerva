//! Untyped JSON built-ins and the typed encoder (RFC-043), shared by the interpreter and generated programs.
use crate::jsonval::parse;
use crate::prelude::*;

type J = serde_json::Value;

/// `std_json_get`, `_kind`, `_valid`, `_items`, `_kinds`, `_array`, `_set` and `std_json_pretty`; `None` for any other name.
pub fn call(name: &str, args: &[Value]) -> Option<R> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some((|| -> R {
        match name {
            "std_json_get" => {
                let (Value::Str(doc), Value::Str(k)) = (&args[0], &args[1]) else { return Err(RtError::new(ErrorKind::Internal, "std_json_get needs text".into())) };
                let found = serde_json::from_str::<J>(doc).ok().and_then(|v| match v.get(k.as_str())? {
                    J::String(s) => Some(s.clone()),
                    J::Number(n) => Some(n.to_string()),
                    J::Bool(b) => Some(b.to_string()),
                    J::Null => None,
                    nested => Some(nested.to_string()),
                });
                return Ok(found.map_or(Value::NoneV, |s| Value::SomeV(Box::new(Value::Str(s)))));
            }
            "std_json_kind" => {
                let (Value::Str(doc), Value::Str(k)) = (&args[0], &args[1]) else { return Err(RtError::new(ErrorKind::Internal, "std_json_kind needs text".into())) };
                // the JSON type of a top-level field, which std_json_get erases; none when the key is absent or doc is not an object
                let kind = serde_json::from_str::<J>(doc).ok().and_then(|v| {
                    Some(match v.get(k.as_str())? {
                        J::String(_) => "string",
                        J::Number(_) => "number",
                        J::Bool(_) => "boolean",
                        J::Null => "null",
                        J::Object(_) => "object",
                        J::Array(_) => "array",
                    })
                });
                return Ok(kind.map_or(Value::NoneV, |s| Value::SomeV(Box::new(Value::Str(s.into())))));
            }
            "std_json_valid" => {
                let Value::Str(doc) = &args[0] else { return Err(RtError::new(ErrorKind::Internal, "std_json_valid needs text".into())) };
                return Ok(Value::Bool(serde_json::from_str::<J>(doc).is_ok()));
            }
            "std_json_items" => {
                let Value::Str(doc) = &args[0] else { return Err(RtError::new(ErrorKind::Internal, "std_json_items needs text".into())) };
                // a JSON array becomes its elements as text (strings unquoted, objects and arrays as JSON); anything else is empty
                let items = match serde_json::from_str::<J>(doc) {
                    Ok(J::Array(a)) => a.into_iter().map(|v| Value::Str(match v { J::String(s) => s, o => o.to_string() })).collect(),
                    _ => vec![],
                };
                return Ok(Value::List(items.into()));
            }
            "std_json_kinds" => {
                let Value::Str(doc) = &args[0] else { return Err(RtError::new(ErrorKind::Internal, "std_json_kinds needs text".into())) };
                // one parse for every element of a JSON array (the per-element form of std_json_kind); anything else is empty
                let kinds = match serde_json::from_str::<J>(doc) {
                    Ok(J::Array(a)) => a.iter().map(|v| Value::Str(match v {
                        J::String(_) => "string",
                        J::Number(_) => "number",
                        J::Bool(_) => "boolean",
                        J::Null => "null",
                        J::Object(_) => "object",
                        J::Array(_) => "array",
                    }.into())).collect(),
                    _ => vec![],
                };
                return Ok(Value::List(kinds.into()));
            }
            "std_json_array" => {
                let Value::List(items) = &args[0] else { return Err(RtError::new(ErrorKind::Internal, "std_json_array needs a list of text".into())) };
                // each item becomes a JSON string, escaped once, in one pass
                let strs = items.iter().map(|v| match v { Value::Str(s) => Ok(J::String(s.clone())), _ => Err(RtError::new(ErrorKind::Internal, "std_json_array needs a list of text".into())) }).collect::<Result<Vec<_>, _>>()?;
                return Ok(Value::Str(J::Array(strs).to_string()));
            }
            "std_json_set" => {
                let (Value::Str(doc), Value::Str(k), Value::Str(v)) = (&args[0], &args[1], &args[2]) else { return Err(RtError::new(ErrorKind::Internal, "std_json_set needs text".into())) };
                let mut j: J = serde_json::from_str(doc).map_err(|_| RtError::new(ErrorKind::Internal, "std_json_set: not JSON".into()))?;
                let obj = j.as_object_mut().ok_or_else(|| RtError::new(ErrorKind::Internal, "std_json_set: not a JSON object".into()))?;
                obj.insert(k.clone(), J::String(v.clone()));
                return Ok(Value::Str(j.to_string()));
            }
            "std_json_pretty" => {
                let Some(Value::Str(raw)) = args.first() else { return Err(RtError::new(ErrorKind::Internal, "pretty needs text".into())) };
                Ok(match parse(raw) {
                    Ok(_) => Value::OkV(Box::new(Value::Str(pretty(raw)))),
                    Err(e) => Value::ErrV(Box::new(Value::Str(e))),
                })
            }
            _ => Err(RtError::new(ErrorKind::Internal, "not a json built-in".into())),
        }
    })())
}

pub const NAMES: &[&str] = &["std_json_get", "std_json_kind", "std_json_valid", "std_json_items", "std_json_kinds", "std_json_array", "std_json_set", "std_json_pretty"];

/// Two-space indented JSON, same key order and number text as the input (`raw` is already known to be valid).
fn pretty(raw: &str) -> String {
    let (mut out, mut depth) = (String::new(), 0usize);
    let mut chars = raw.chars().peekable();
    let nl = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push('"');
                while let Some(s) = chars.next() {
                    out.push(s);
                    if s == '\\' {
                        out.extend(chars.next());
                    } else if s == '"' {
                        break;
                    }
                }
            }
            '{' | '[' => {
                out.push(c);
                while chars.peek().is_some_and(|w| w.is_whitespace()) {
                    chars.next();
                }
                if matches!(chars.peek(), Some('}' | ']')) {
                    out.extend(chars.next());
                } else {
                    depth += 1;
                    nl(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                nl(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(',');
                nl(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    out
}


fn dec_text(m: i128, s: u32) -> String {
    let digits = format!("{:0>width$}", m.unsigned_abs(), width = s as usize + 1);
    let (int, frac) = digits.split_at(digits.len() - s as usize);
    let sign = if m < 0 { "-" } else { "" };
    if s == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") }
}

fn key_text(k: &Key) -> String {
    match k {
        Key::Int(n) => n.to_string(),
        Key::Bool(b) => b.to_string(),
        Key::Str(s) | Key::Variant(s) => s.clone(),
        Key::Rec(n, _) => n.clone(), // the checker refuses a Map keyed by a record in JSON
    }
}

pub fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// `to_json(v)`: records in declaration order, enums as their variant name (`is_variant` tells which fieldless records are one), `Option` as null.
pub fn encode(v: &Value, is_variant: &dyn Fn(&str) -> bool) -> Result<String, RtError> {
    let bad = || RtError::new(ErrorKind::Internal, "to_json: this value has no JSON form (a Secret, class instance, lock, task, Result or unit)".into());
    Ok(match v {
        Value::Int(n) => n.to_string(),
        Value::Str(s) => quote(s),
        Value::Bool(b) => b.to_string(),
        Value::Dec(m, s) => dec_text(*m, *s),
        Value::NoneV => "null".into(),
        Value::SomeV(x) => encode(x, is_variant)?,
        Value::List(xs) => format!("[{}]", xs.iter().map(|x| encode(x, is_variant)).collect::<Result<Vec<_>, _>>()?.join(",")),
        Value::Map(m) => format!("{{{}}}", m.iter().map(|(k, x)| Ok(format!("{}:{}", quote(&key_text(k)), encode(x, is_variant)?))).collect::<Result<Vec<_>, RtError>>()?.join(",")),
        Value::Set(s) => format!("[{}]", s.iter().map(|k| encode(&k.value(), is_variant)).collect::<Result<Vec<_>, _>>()?.join(",")),
        Value::Rec(n, fs) if fs.is_empty() && is_variant(n) => quote(n),
        Value::Rec(_, fs) => format!("{{{}}}", fs.iter().map(|(k, x)| Ok(format!("{}:{}", quote(k), encode(x, is_variant)?))).collect::<Result<Vec<_>, RtError>>()?.join(",")),
        _ => return Err(bad()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_keeps_order_and_numbers() {
        assert_eq!(pretty(r#"{"b":1.50,"a":[1,{"x":"q\"]"}],"e":{},"f":[]}"#), "{\n  \"b\": 1.50,\n  \"a\": [\n    1,\n    {\n      \"x\": \"q\\\"]\"\n    }\n  ],\n  \"e\": {},\n  \"f\": []\n}");
        assert_eq!(pretty("[ ]"), "[]");
        assert_eq!(pretty("7"), "7");
    }

    #[test]
    fn strict_parse_refuses_duplicates() {
        assert!(parse(r#"{"a":1,"a":2}"#).is_err());
        assert!(parse(r#"{"a":1}"#).is_ok());
    }
}
