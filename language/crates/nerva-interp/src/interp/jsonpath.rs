//! Reading and editing a JSON document held as text by path (RFC-043 `Json.at` and friends): `a.b[0].c`, a leading
//! `$` is allowed, `["a.b"]` quotes a key, an empty path or `$` is the whole document. Documents are parsed strictly
//! (a duplicate key is an `Err`); results are compact JSON with keys sorted.
use super::json::{kind, parse, parse_decimal};
use super::*;
use serde_json::Value as J;

#[derive(Debug, PartialEq)]
enum Seg {
    Key(String),
    Idx(usize),
}

fn parse_path(p: &str) -> Result<Vec<Seg>, String> {
    let bad = |why: &str| format!("bad path `{p}`: {why}");
    let (dollar, p) = p.strip_prefix('$').map_or((false, p), |r| (true, r));
    let (mut out, mut rest) = (vec![], p);
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('[') {
            if r.starts_with('"') {
                let mut de = serde_json::Deserializer::from_str(r).into_iter::<String>();
                let key = de.next().ok_or_else(|| bad("empty `[]`"))?.map_err(|_| bad("bad quoted key"))?;
                rest = r[de.byte_offset()..].strip_prefix(']').ok_or_else(|| bad("expected `]`"))?;
                out.push(Seg::Key(key));
            } else {
                let (n, r) = r.split_once(']').ok_or_else(|| bad("expected `]`"))?;
                if n.is_empty() || !n.bytes().all(|c| c.is_ascii_digit()) {
                    return Err(bad("an index is digits"));
                }
                out.push(Seg::Idx(n.parse().map_err(|_| bad("index too large"))?));
                rest = r;
            }
        } else {
            let r = rest.strip_prefix('.').filter(|_| dollar || !out.is_empty()).unwrap_or(rest);
            let end = r.find(['.', '[']).unwrap_or(r.len());
            if end == 0 {
                return Err(bad("empty name"));
            }
            out.push(Seg::Key(r[..end].into()));
            rest = &r[end..];
        }
    }
    Ok(out)
}

fn get<'a>(mut j: &'a J, segs: &[Seg]) -> Option<&'a J> {
    for s in segs {
        j = match (s, j) {
            (Seg::Key(k), J::Object(m)) => m.get(k)?,
            (Seg::Idx(i), J::Array(a)) => a.get(*i)?,
            _ => return None,
        };
    }
    Some(j)
}

fn set(j: &mut J, segs: &[Seg], v: J) -> Result<(), String> {
    let Some((first, rest)) = segs.split_first() else {
        *j = v;
        return Ok(());
    };
    match first {
        Seg::Key(k) => {
            if j.is_null() {
                *j = J::Object(Default::default());
            }
            let J::Object(m) = j else { return Err(format!("expected object at `{k}`, found {}", kind(j))) };
            set(m.entry(k.clone()).or_insert(J::Null), rest, v)
        }
        Seg::Idx(i) => {
            if j.is_null() {
                *j = J::Array(vec![]);
            }
            let J::Array(a) = j else { return Err(format!("expected list at [{i}], found {}", kind(j))) };
            if *i > a.len() {
                return Err(format!("index {i} is past the end of a list of {}", a.len()));
            }
            if *i == a.len() {
                a.push(J::Null);
            }
            set(&mut a[*i], rest, v)
        }
    }
}

fn remove(j: &mut J, segs: &[Seg]) -> Result<(), String> {
    let Some((last, init)) = segs.split_last() else { return Err("cannot remove the whole document".into()) };
    let mut cur = j;
    for s in init {
        cur = match (s, cur) {
            (Seg::Key(k), J::Object(m)) => match m.get_mut(k) {
                Some(x) => x,
                None => return Ok(()),
            },
            (Seg::Idx(i), J::Array(a)) => match a.get_mut(*i) {
                Some(x) => x,
                None => return Ok(()),
            },
            _ => return Ok(()),
        };
    }
    match (last, cur) {
        (Seg::Key(k), J::Object(m)) => {
            m.remove(k);
        }
        (Seg::Idx(i), J::Array(a)) if *i < a.len() => {
            a.remove(*i);
        }
        _ => {}
    }
    Ok(())
}

/// RFC 7396 JSON Merge Patch: an object patch merges key by key, `null` removes a key, anything else replaces.
fn merge(t: &mut J, p: &J) {
    let J::Object(pm) = p else {
        *t = p.clone();
        return;
    };
    if !t.is_object() {
        *t = J::Object(Default::default());
    }
    if let J::Object(tm) = t {
        for (k, v) in pm {
            if v.is_null() {
                tm.remove(k);
            } else {
                merge(tm.entry(k.clone()).or_insert(J::Null), v);
            }
        }
    }
}

fn text_of(j: &J) -> String {
    serde_json::to_string(j).unwrap_or_default()
}

fn wrap(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => Value::OkV(Box::new(v)),
        Err(e) => Value::ErrV(Box::new(Value::Str(e))),
    }
}

fn some(v: Value) -> Value {
    Value::SomeV(Box::new(v))
}

/// The typed read of a node: absent or `null` is `None`, a node of another type is an `Err` naming the path.
fn typed(j: &J, at: &str, name: &str) -> Result<Value, String> {
    let wrong = |want: &str| format!("{at}: expected {want}, found {}", kind(j));
    match name {
        "std_json_text_at" => j.as_str().map(|s| some(Value::Str(s.into()))).ok_or_else(|| wrong("text")),
        "std_json_integer_at" => j.as_i64().map(|n| some(Value::Int(n))).ok_or_else(|| wrong("integer")),
        "std_json_bool_at" => j.as_bool().map(|b| some(Value::Bool(b))).ok_or_else(|| wrong("bool")),
        _ => match j {
            J::Number(n) => parse_decimal(&n.to_string()),
            J::String(s) => parse_decimal(s),
            _ => None,
        }
        .map(some)
        .ok_or_else(|| wrong("decimal")),
    }
}

impl<'a> Interp<'a> {
    pub(super) fn jsonpath(&self, name: &str, a: &[Value]) -> R {
        // the checker types every argument as text, so a miss here is an internal error shown as an `Err`
        let text = |i: usize| if let Some(Value::Str(s)) = a.get(i) { Ok(s.as_str()) } else { Err(format!("{name} needs text")) };
        let doc = || parse(text(0)?).map_err(|e| format!("not JSON: {e}"));
        let r: Result<Value, String> = (|| {
            Ok(match name {
                "std_json_compact" => Value::Str(text_of(&doc()?)),
                "std_json_merge" => {
                    let (mut base, patch) = (doc()?, parse(text(1)?).map_err(|e| format!("patch is not JSON: {e}"))?);
                    merge(&mut base, &patch);
                    Value::Str(text_of(&base))
                }
                _ => {
                    let (j, p) = (doc()?, text(1)?);
                    let segs = parse_path(p)?;
                    let at = if p.starts_with('$') { p.to_string() } else { format!("${}{p}", if p.starts_with('[') || p.is_empty() { "" } else { "." }) };
                    match name {
                        "std_json_at" => get(&j, &segs).map_or(Value::NoneV, |n| some(Value::Str(text_of(n)))),
                        "std_json_text_at" | "std_json_integer_at" | "std_json_decimal_at" | "std_json_bool_at" => match get(&j, &segs) {
                            None | Some(J::Null) => Value::NoneV,
                            Some(n) => typed(n, &at, name)?,
                        },
                        "std_json_length_at" => match get(&j, &segs) {
                            None => Value::NoneV,
                            Some(J::Array(x)) => some(Value::Int(x.len() as i64)),
                            Some(J::Object(m)) => some(Value::Int(m.len() as i64)),
                            Some(J::String(s)) => some(Value::Int(s.chars().count() as i64)),
                            Some(n) => return Err(format!("{at}: expected list, object or text, found {}", kind(n))),
                        },
                        "std_json_keys_at" => match get(&j, &segs) {
                            None => Value::NoneV,
                            Some(J::Object(m)) => some(Value::list(m.keys().map(|k| Value::Str(k.clone())).collect())),
                            Some(n) => return Err(format!("{at}: expected object, found {}", kind(n))),
                        },
                        "std_json_set_at" => {
                            let mut j = j;
                            set(&mut j, &segs, parse(text(2)?).map_err(|e| format!("value is not JSON: {e}"))?)?;
                            Value::Str(text_of(&j))
                        }
                        "std_json_remove_at" => {
                            let mut j = j;
                            remove(&mut j, &segs)?;
                            Value::Str(text_of(&j))
                        }
                        _ => return Err(format!("unknown json function {name}")),
                    }
                }
            })
        })();
        Ok(wrap(r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(s: &str) -> J {
        parse(s).unwrap()
    }

    #[test]
    fn paths_parse() {
        assert_eq!(parse_path("a.b[0].c").unwrap(), [Seg::Key("a".into()), Seg::Key("b".into()), Seg::Idx(0), Seg::Key("c".into())]);
        assert_eq!(parse_path("$.a[\"x.y\"][2]").unwrap(), [Seg::Key("a".into()), Seg::Key("x.y".into()), Seg::Idx(2)]);
        assert_eq!(parse_path("$").unwrap(), []);
        assert_eq!(parse_path("").unwrap(), []);
        assert_eq!(parse_path("[0].a").unwrap(), [Seg::Idx(0), Seg::Key("a".into())]);
        for bad in ["a..b", "a.", "a[", "a[x]", "a[]", "a[\"b\"", ".a"] {
            assert!(parse_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads() {
        let d = j(r#"{"a":{"b":[10,{"c":"x"}]},"n":null}"#);
        assert_eq!(get(&d, &parse_path("a.b[1].c").unwrap()), Some(&J::String("x".into())));
        assert_eq!(get(&d, &parse_path("a.b[5]").unwrap()), None);
        assert_eq!(get(&d, &parse_path("a.b.c").unwrap()), None);
        assert_eq!(get(&d, &[]), Some(&d));
    }

    #[test]
    fn sets_and_removes() {
        let mut d = j(r#"{"a":[1,2]}"#);
        set(&mut d, &parse_path("a[2]").unwrap(), j("3")).unwrap();
        set(&mut d, &parse_path("b.c[0]").unwrap(), j("true")).unwrap();
        assert_eq!(text_of(&d), r#"{"a":[1,2,3],"b":{"c":[true]}}"#);
        assert!(set(&mut d, &parse_path("a[9]").unwrap(), j("1")).is_err());
        assert!(set(&mut d, &parse_path("a.x").unwrap(), j("1")).is_err());
        remove(&mut d, &parse_path("a[0]").unwrap()).unwrap();
        remove(&mut d, &parse_path("b.zzz.q").unwrap()).unwrap();
        remove(&mut d, &parse_path("b.c").unwrap()).unwrap();
        assert_eq!(text_of(&d), r#"{"a":[2,3],"b":{}}"#);
        assert!(remove(&mut d, &[]).is_err());
    }

    #[test]
    fn merge_patch_rfc7396() {
        let mut t = j(r#"{"a":"b","c":{"d":"e","f":"g"}}"#);
        merge(&mut t, &j(r#"{"a":"z","c":{"f":null}}"#));
        assert_eq!(text_of(&t), r#"{"a":"z","c":{"d":"e"}}"#);
        let mut t = j(r#"{"a":[1]}"#);
        merge(&mut t, &j(r#"{"a":{"b":1}}"#));
        assert_eq!(text_of(&t), r#"{"a":{"b":1}}"#);
        let mut t = j(r#"{"a":1}"#);
        merge(&mut t, &j("[1]"));
        assert_eq!(text_of(&t), "[1]");
    }
}
