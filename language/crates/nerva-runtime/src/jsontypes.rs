//! Typed JSON decoding (RFC-043): `Json.decode(raw, Card)` and `Json.decode_list`. The program's types come as a `Types` table,
//! built by the interpreter from its items and by generated code from the program it was made from.
use crate::jsonval::{kind, parse, parse_decimal};
use crate::prelude::*;
use std::collections::HashMap;

type J = serde_json::Value;

/// A type as written: a name and its arguments (`List<Card>` is `List` with `[Card]`).
#[derive(Clone, Debug)]
pub struct Ty {
    pub name: String,
    pub args: Vec<Ty>,
}

impl Ty {
    pub fn new(name: &str, args: Vec<Ty>) -> Ty {
        Ty { name: name.to_string(), args }
    }
}

/// The program's newtypes, fieldless enums and plain records (fields in declaration order).
#[derive(Default, Debug)]
pub struct Types {
    pub aliases: HashMap<String, Ty>,
    pub enums: HashMap<String, Vec<String>>,
    pub records: HashMap<String, Vec<(String, Ty)>>,
}

impl Types {
    /// `std_from_json(raw, type)` and `std_from_json_list(raw, type)`: `Ok(value)` or `Err(path: reason)`.
    pub fn from_json(&self, name: &str, raw: &str, ty: &str) -> Value {
        let target = Ty::new(ty, vec![]);
        let target = if name == "std_from_json_list" { Ty::new("List", vec![target]) } else { target };
        match parse(raw).and_then(|j| self.decode(&j, &target, "$")) {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        }
    }

    /// Strict JSON text decoded as `t`.
    pub fn decode_raw(&self, raw: &str, t: &Ty) -> Result<Value, String> {
        parse(raw).and_then(|j| self.decode(&j, t, "$"))
    }

    /// A `Map` key read from a JSON object key: text, integer, bool, an enum, or an alias of one.
    fn decode_key(&self, k: &str, t: &Ty) -> Result<Key, String> {
        match t.name.as_str() {
            "text" => Ok(Key::Str(k.into())),
            "integer" => k.parse().map(Key::Int).map_err(|_| format!("key `{k}` is not an integer")),
            "bool" => k.parse().map(Key::Bool).map_err(|_| format!("key `{k}` is not a bool")),
            n => match (self.aliases.get(n), self.enums.get(n)) {
                (Some(inner), _) => self.decode_key(k, inner),
                (_, Some(vs)) if vs.iter().any(|v| v == k) => Ok(Key::Variant(k.into())),
                (_, Some(vs)) => Err(format!("key `{k}` is not one of {}", vs.join(", "))),
                _ => Err(format!("`{n}` cannot be a Map key")),
            },
        }
    }

    pub fn decode(&self, j: &J, t: &Ty, path: &str) -> Result<Value, String> {
        let want = |what: &str| format!("{path}: expected {what}, found {}", kind(j));
        match (t.name.as_str(), t.args.as_slice()) {
            ("integer", []) => j.as_i64().map(Value::Int).ok_or_else(|| want("integer")),
            ("text", []) => j.as_str().map(|s| Value::Str(s.into())).ok_or_else(|| want("text")),
            ("bool", []) => j.as_bool().map(Value::Bool).ok_or_else(|| want("bool")),
            ("decimal", []) => match j {
                J::Number(n) => parse_decimal(&n.to_string()),
                J::String(s) => parse_decimal(s),
                _ => None,
            }
            .ok_or_else(|| want("decimal")),
            ("List", [e]) => {
                let J::Array(xs) = j else { return Err(want("list")) };
                xs.iter().enumerate().map(|(i, x)| self.decode(x, e, &format!("{path}[{i}]"))).collect::<Result<Vec<_>, _>>().map(Value::list)
            }
            ("Map", [kt, vt]) => {
                let J::Object(m) = j else { return Err(want("object (Map)")) };
                let mut out = im::OrdMap::new();
                for (k, x) in m {
                    let key = self.decode_key(k, kt).map_err(|e| format!("{path}: {e}"))?;
                    out.insert(key, self.decode(x, vt, &format!("{path}.{k}"))?);
                }
                Ok(Value::Map(out))
            }
            ("Set", [e]) => {
                let J::Array(xs) = j else { return Err(want("list (Set)")) };
                let mut out = im::OrdSet::new();
                for (i, x) in xs.iter().enumerate() {
                    let at = format!("{path}[{i}]");
                    let v = self.decode(x, e, &at)?;
                    if out.insert(Key::of(&v).ok_or_else(|| format!("{at}: not a valid Set item"))?).is_some() {
                        return Err(format!("{at}: duplicate Set item"));
                    }
                }
                Ok(Value::Set(out))
            }
            ("Option", [e]) => if j.is_null() { Ok(Value::NoneV) } else { self.decode(j, e, path).map(|v| Value::SomeV(Box::new(v))) },
            (n, []) => {
                if let Some(inner) = self.aliases.get(n) {
                    return self.decode(j, inner, path);
                }
                if let Some(vs) = self.enums.get(n) {
                    let s = j.as_str().ok_or_else(|| want(&format!("one of {}", vs.join(", "))))?;
                    return if vs.iter().any(|v| v == s) { Ok(Value::Rec(s.into(), vec![])) } else { Err(format!("{path}: `{s}` is not one of {}", vs.join(", "))) };
                }
                let Some(fields) = self.records.get(n) else { return Err(format!("{path}: `{n}` has no JSON form")) };
                let J::Object(m) = j else { return Err(want(&format!("object ({n})"))) };
                if let Some(k) = m.keys().find(|k| !fields.iter().any(|(f, _)| &f == k)) {
                    return Err(format!("{path}: unknown field `{k}` for {n}"));
                }
                let mut out = vec![];
                for (name, ty) in fields {
                    let at = format!("{path}.{name}");
                    let v = match m.get(name) {
                        Some(x) => self.decode(x, ty, &at)?,
                        None if ty.name == "Option" => Value::NoneV,
                        None => return Err(format!("{at}: missing field")),
                    };
                    out.push((name.clone(), v));
                }
                Ok(Value::Rec(n.into(), out))
            }
            _ => Err(format!("{path}: `{}` has no JSON form", t.name)),
        }
    }
}
