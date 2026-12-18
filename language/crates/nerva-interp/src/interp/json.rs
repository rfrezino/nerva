//! Typed JSON (RFC-043): `to_json(v)`, `from_json(raw, T)`, `from_json_list(raw, T)`.
//! Strict: a duplicate key, an unknown field, a missing non-Option field or a wrong type is an `Err` naming the path.
//! Records encode in declaration order, enums as their variant name, `Option` as null, aliases as their inner type.
use super::*;
use serde::de::{self, Deserialize, MapAccess, SeqAccess, Visitor};
use serde_json::Value as J;
use std::fmt;

/// `serde_json::Value` that refuses a repeated object key (serde_json keeps the last one silently).
struct Strict(J);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Strict;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON value")
            }
            fn visit_bool<E>(self, b: bool) -> Result<Strict, E> {
                Ok(Strict(J::Bool(b)))
            }
            fn visit_i64<E>(self, n: i64) -> Result<Strict, E> {
                Ok(Strict(n.into()))
            }
            fn visit_u64<E>(self, n: u64) -> Result<Strict, E> {
                Ok(Strict(n.into()))
            }
            fn visit_f64<E>(self, n: f64) -> Result<Strict, E> {
                Ok(Strict(serde_json::Number::from_f64(n).map_or(J::Null, J::Number)))
            }
            fn visit_str<E>(self, s: &str) -> Result<Strict, E> {
                Ok(Strict(J::String(s.into())))
            }
            fn visit_unit<E>(self) -> Result<Strict, E> {
                Ok(Strict(J::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Strict, A::Error> {
                let mut v = vec![];
                while let Some(Strict(x)) = a.next_element()? {
                    v.push(x);
                }
                Ok(Strict(J::Array(v)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Strict, A::Error> {
                let mut m = serde_json::Map::new();
                // `arbitrary_precision` hands a number over as a one-key map holding its digits, so a decimal keeps every digit
                let Some(first) = a.next_key::<String>()? else { return Ok(Strict(J::Object(m))) };
                if first == "$serde_json::private::Number" {
                    let digits: String = a.next_value()?;
                    return digits.parse::<serde_json::Number>().map(|n| Strict(J::Number(n))).map_err(de::Error::custom);
                }
                let Strict(x) = a.next_value::<Strict>()?;
                m.insert(first, x);
                while let Some((k, Strict(x))) = a.next_entry::<String, Strict>()? {
                    if m.contains_key(&k) {
                        return Err(de::Error::custom(format!("duplicate key `{k}`")));
                    }
                    m.insert(k, x);
                }
                Ok(Strict(J::Object(m)))
            }
        }
        d.deserialize_any(V)
    }
}

pub(super) fn parse(raw: &str) -> Result<J, String> {
    serde_json::from_str::<Strict>(raw).map(|s| s.0).map_err(|e| e.to_string())
}

pub(super) fn parse_decimal(t: &str) -> Option<Value> {
    let (int, frac) = t.split_once('.').unwrap_or((t, ""));
    let digits = int.strip_prefix('-').unwrap_or(int);
    if digits.is_empty() || !digits.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let m: i128 = format!("{int}{frac}").parse().ok()?;
    let m = if int.starts_with('-') && m > 0 { -m } else { m };
    Some(crate::ops::dec_norm(m, frac.len() as u32))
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

pub(super) fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

fn bad(msg: impl Into<String>) -> Ctl {
    Ctl::Fail(ErrorKind::Internal, msg.into())
}

impl<'a> Interp<'a> {
    pub(super) fn json(&mut self, name: &str, args: &[Value]) -> R {
        if name == "std_to_json" {
            return Ok(Value::Str(self.encode(&args[0])?));
        }
        let (Value::Str(raw), Value::Str(ty)) = (&args[0], &args[1]) else { return Err(bad(format!("{name} needs text and a type name"))) };
        let target = TypeRef { name: ty.clone(), args: vec![], pos: Pos { line: 0, col: 0 } };
        let target = if name == "std_from_json_list" { TypeRef { name: "List".into(), args: vec![target], pos: Pos { line: 0, col: 0 } } } else { target };
        let out = parse(raw).and_then(|j| self.decode(&j, &target, "$"));
        Ok(match out {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }

    /// Strict JSON text decoded as `t` (used by the router for request bodies and path parameters).
    pub(super) fn decode_raw(&self, raw: &str, t: &TypeRef) -> Result<Value, String> {
        parse(raw).and_then(|j| self.decode(&j, t, "$"))
    }

    pub(super) fn encode_value(&self, v: &Value) -> Result<String, Ctl> {
        self.encode(v)
    }

    /// `Json.pretty(doc)`: `Err` when `doc` is not valid JSON.
    pub(super) fn json_pretty(&self, args: &[Value]) -> R {
        let Some(Value::Str(raw)) = args.first() else { return Err(bad("pretty needs text")) };
        Ok(match parse(raw) {
            Ok(_) => Value::OkV(Box::new(Value::Str(pretty(raw)))),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }

    fn encode(&self, v: &Value) -> Result<String, Ctl> {
        Ok(match v {
            Value::Int(n) => n.to_string(),
            Value::Str(s) => quote(s),
            Value::Bool(b) => b.to_string(),
            Value::Dec(m, s) => dec_text(*m, *s),
            Value::NoneV => "null".into(),
            Value::SomeV(x) => self.encode(x)?,
            Value::List(xs) => format!("[{}]", xs.iter().map(|x| self.encode(x)).collect::<Result<Vec<_>, _>>()?.join(",")),
            Value::Map(m) => format!("{{{}}}", m.iter().map(|(k, x)| Ok(format!("{}:{}", quote(&key_text(k)), self.encode(x)?))).collect::<Result<Vec<_>, Ctl>>()?.join(",")),
            Value::Set(s) => format!("[{}]", s.iter().map(|k| self.encode(&k.value())).collect::<Result<Vec<_>, _>>()?.join(",")),
            Value::Rec(n, fs) if fs.is_empty() && self.variants.contains(n.as_str()) => quote(n),
            Value::Rec(_, fs) => format!("{{{}}}", fs.iter().map(|(k, x)| Ok(format!("{}:{}", quote(k), self.encode(x)?))).collect::<Result<Vec<_>, Ctl>>()?.join(",")),
            _ => return Err(bad("to_json: this value has no JSON form (a Secret, class instance, lock, task, Result or unit)")),
        })
    }

    /// A `Map` key read from a JSON object key: text, integer, bool, an enum, or an alias of one.
    fn decode_key(&self, k: &str, t: &TypeRef) -> Result<Key, String> {
        match t.name.as_str() {
            "text" => Ok(Key::Str(k.into())),
            "integer" => k.parse().map(Key::Int).map_err(|_| format!("key `{k}` is not an integer")),
            "bool" => k.parse().map(Key::Bool).map_err(|_| format!("key `{k}` is not a bool")),
            n => match (self.aliases.get(n), self.enums.get(n)) {
                (Some(inner), _) => self.decode_key(k, inner),
                (_, Some(vs)) if vs.contains(&k) => Ok(Key::Variant(k.into())),
                (_, Some(vs)) => Err(format!("key `{k}` is not one of {}", vs.join(", "))),
                _ => Err(format!("`{n}` cannot be a Map key")),
            },
        }
    }

    fn decode(&self, j: &J, t: &TypeRef, path: &str) -> Result<Value, String> {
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
                    return if vs.contains(&s) { Ok(Value::Rec(s.into(), vec![])) } else { Err(format!("{path}: `{s}` is not one of {}", vs.join(", "))) };
                }
                let Some(r) = self.records.get(n).filter(|r| r.class.is_none()) else { return Err(format!("{path}: `{n}` has no JSON form")) };
                let J::Object(m) = j else { return Err(want(&format!("object ({n})"))) };
                if let Some(k) = m.keys().find(|k| !r.fields.iter().any(|f| &f.name == *k)) {
                    return Err(format!("{path}: unknown field `{k}` for {n}"));
                }
                let mut out = vec![];
                for f in &r.fields {
                    let at = format!("{path}.{}", f.name);
                    let v = match m.get(&f.name) {
                        Some(x) => self.decode(x, &f.ty, &at)?,
                        None if f.ty.name == "Option" => Value::NoneV,
                        None => return Err(format!("{at}: missing field")),
                    };
                    out.push((f.name.clone(), v));
                }
                Ok(Value::Rec(n.into(), out))
            }
            _ => Err(format!("{path}: `{}` has no JSON form", t.name)),
        }
    }
}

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

pub(super) fn kind(j: &J) -> &'static str {
    match j {
        J::Null => "null",
        J::Bool(_) => "bool",
        J::Number(_) => "number",
        J::String(_) => "text",
        J::Array(_) => "list",
        J::Object(_) => "object",
    }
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
