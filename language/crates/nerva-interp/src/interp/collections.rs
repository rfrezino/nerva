//! `Map<K, V>` and `Set<T>` host primitives (RFC-043). Ordered by key, immutable: every change returns a new value.
//! Shortcut: a change copies the whole collection (O(n)); move to a persistent structure when a benchmark needs it.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn key(v: &Value, name: &str) -> Result<Key, Ctl> {
    Key::of(v).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("{name}: a key is an integer, text, bool, a record of those or enum variant")))
}

impl<'a> Interp<'a> {
    pub(super) fn collections(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name}: wrong arguments"));
        let some = |v: Value| Value::SomeV(Box::new(v));
        Ok(match (name, a) {
            ("std_map_new", []) => Value::Map(Arc::new(BTreeMap::new())),
            ("std_map_set", [Value::Map(m), k, v]) => {
                let mut m = (**m).clone();
                m.insert(key(k, name)?, v.clone());
                Value::Map(Arc::new(m))
            }
            ("std_map_get", [Value::Map(m), k]) => m.get(&key(k, name)?).cloned().map_or(Value::NoneV, some),
            ("std_map_has", [Value::Map(m), k]) => Value::Bool(m.contains_key(&key(k, name)?)),
            ("std_map_remove", [Value::Map(m), k]) => {
                let mut m = (**m).clone();
                m.remove(&key(k, name)?);
                Value::Map(Arc::new(m))
            }
            ("std_map_keys", [Value::Map(m)]) => Value::list(m.keys().map(Key::value).collect()),
            ("std_map_values", [Value::Map(m)]) => Value::list(m.values().cloned().collect()),
            ("std_map_count", [Value::Map(m)]) => Value::Int(m.len() as i64),
            ("std_set_new", []) => Value::Set(Arc::new(BTreeSet::new())),
            ("std_set_add", [Value::Set(s), x]) => {
                let mut s = (**s).clone();
                s.insert(key(x, name)?);
                Value::Set(Arc::new(s))
            }
            ("std_set_has", [Value::Set(s), x]) => Value::Bool(s.contains(&key(x, name)?)),
            ("std_set_remove", [Value::Set(s), x]) => {
                let mut s = (**s).clone();
                s.remove(&key(x, name)?);
                Value::Set(Arc::new(s))
            }
            ("std_set_items", [Value::Set(s)]) => Value::list(s.iter().map(Key::value).collect()),
            ("std_set_count", [Value::Set(s)]) => Value::Int(s.len() as i64),
            ("std_set_union", [Value::Set(x), Value::Set(y)]) => Value::Set(Arc::new(x.union(y).cloned().collect())),
            ("std_set_difference", [Value::Set(x), Value::Set(y)]) => Value::Set(Arc::new(x.difference(y).cloned().collect())),
            ("std_option_unwrap_or", [Value::SomeV(x), _]) => (**x).clone(),
            ("std_option_unwrap_or", [Value::NoneV, d]) => d.clone(),
            ("std_option_is_some", [Value::SomeV(_)]) => Value::Bool(true),
            ("std_option_is_some", [Value::NoneV]) => Value::Bool(false),
            ("std_option_is_none", [Value::SomeV(_)]) => Value::Bool(false),
            ("std_option_is_none", [Value::NoneV]) => Value::Bool(true),
            ("std_result_unwrap_or", [Value::OkV(x), _]) => (**x).clone(),
            ("std_result_unwrap_or", [Value::ErrV(_), d]) => d.clone(),
            ("std_result_is_ok", [Value::OkV(_)]) => Value::Bool(true),
            ("std_result_is_ok", [Value::ErrV(_)]) => Value::Bool(false),
            ("std_result_is_err", [Value::OkV(_)]) => Value::Bool(false),
            ("std_result_is_err", [Value::ErrV(_)]) => Value::Bool(true),
            ("std_result_ok", [Value::OkV(x)]) => some((**x).clone()),
            ("std_result_ok", [Value::ErrV(_)]) => Value::NoneV,
            ("std_result_error", [Value::ErrV(x)]) => some((**x).clone()),
            ("std_result_error", [Value::OkV(_)]) => Value::NoneV,
            _ => return Err(bad()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_round_trip_and_order() {
        for v in [Value::Int(-3), Value::Str("a".into()), Value::Bool(true), Value::Rec("Open".into(), vec![])] {
            assert_eq!(Key::of(&v).unwrap().value(), v);
        }
        let p = Value::Rec("P".into(), vec![("x".into(), Value::Int(1)), ("y".into(), Value::Str("a".into()))]);
        assert_eq!(Key::of(&p).unwrap().value(), p);
        assert!(Key::of(&Value::Rec("P".into(), vec![("x".into(), Value::Dec(15, 1))])).is_none());
        assert!(Key::of(&Value::list(vec![])).is_none());
        let lo = Key::of(&Value::Rec("P".into(), vec![("x".into(), Value::Int(1))])).unwrap();
        let hi = Key::of(&Value::Rec("P".into(), vec![("x".into(), Value::Int(2))])).unwrap();
        assert!(lo < hi);
        assert!(Key::Int(-1) < Key::Int(2) && Key::Str("a".into()) < Key::Str("b".into()));
    }
}
