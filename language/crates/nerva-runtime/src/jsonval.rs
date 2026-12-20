//! Strict JSON parsing shared by the typed codec and the JSON path primitives.
use crate::prelude::*;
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

pub fn parse(raw: &str) -> Result<J, String> {
    serde_json::from_str::<Strict>(raw).map(|s| s.0).map_err(|e| e.to_string())
}

pub fn parse_decimal(t: &str) -> Option<Value> {
    let (int, frac) = t.split_once('.').unwrap_or((t, ""));
    let digits = int.strip_prefix('-').unwrap_or(int);
    if digits.is_empty() || !digits.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let m: i128 = format!("{int}{frac}").parse().ok()?;
    let m = if int.starts_with('-') && m > 0 { -m } else { m };
    Some(dec_norm(m, frac.len() as u32))
}

pub fn kind(j: &J) -> &'static str {
    match j {
        J::Null => "null",
        J::Bool(_) => "bool",
        J::Number(_) => "number",
        J::String(_) => "text",
        J::Array(_) => "list",
        J::Object(_) => "object",
    }
}

