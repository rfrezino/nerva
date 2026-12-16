//! URL text (RFC-043): percent-encoding and query strings. Strict: a malformed `%` escape or bytes that are not
//! UTF-8 are an `Err`, never silently kept. A query value reads `+` as a space; `percent_decode` does not.
use super::*;

fn percent_decode(s: &str, plus: bool) -> Result<String, String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok().filter(|_| h.bytes().all(|c| c.is_ascii_hexdigit())));
                out.push(hex.ok_or_else(|| format!("bad percent escape at byte {i} of `{s}`"))?);
                i += 3;
            }
            b'+' if plus => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| format!("`{s}` is not valid UTF-8 once decoded"))
}

fn percent_encode(s: &str) -> String {
    s.bytes().fold(String::new(), |mut o, c| {
        if c.is_ascii_alphanumeric() || b"-._~".contains(&c) {
            o.push(c as char);
        } else {
            o.push_str(&format!("%{c:02X}"));
        }
        o
    })
}

/// Decoded `(key, value)` pairs of `a=1&b=2`; a key without `=` has the value "". Empty segments are skipped.
fn pairs(q: &str) -> Result<Vec<(String, String)>, String> {
    q.trim_start_matches('?')
        .split('&')
        .filter(|s| !s.is_empty())
        .map(|seg| {
            let (k, v) = seg.split_once('=').unwrap_or((seg, ""));
            Ok((percent_decode(k, true)?, percent_decode(v, true)?))
        })
        .collect()
}

impl<'a> Interp<'a> {
    pub(super) fn url(&self, name: &str, args: &[Value]) -> R {
        let text = |i: usize| if let Some(Value::Str(s)) = args.get(i) { Ok(s.as_str()) } else { Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))) };
        let wrap = |r: Result<Value, String>| match r {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        };
        Ok(match name {
            "std_percent_encode" => Value::Str(percent_encode(text(0)?)),
            "std_percent_decode" => wrap(percent_decode(text(0)?, false).map(Value::Str)),
            "std_query_get" => wrap(pairs(text(0)?).map(|p| p.into_iter().find(|(k, _)| k == text(1).unwrap_or("")).map_or(Value::NoneV, |(_, v)| Value::SomeV(Box::new(Value::Str(v)))))),
            "std_query_keys" => wrap(pairs(text(0)?).map(|p| Value::list(p.into_iter().map(|(k, _)| Value::Str(k)).collect()))),
            _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("unknown url function {name}"))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_is_strict_and_utf8() {
        assert_eq!(percent_decode("a%20b%C3%A9", false).unwrap(), "a bé");
        assert_eq!(percent_decode("a+b", false).unwrap(), "a+b");
        assert_eq!(percent_decode("a+b", true).unwrap(), "a b");
        assert!(percent_decode("%", false).is_err());
        assert!(percent_decode("%4", false).is_err());
        assert!(percent_decode("%zz", false).is_err());
        assert!(percent_decode("%+1", false).is_err());
        assert!(percent_decode("%C3", false).is_err()); // a lone lead byte
        assert!(percent_decode("%F0%28%8C%28", false).is_err());
    }

    #[test]
    fn encode_round_trips() {
        let s = "héllo wörld/?&=+%";
        assert_eq!(percent_decode(&percent_encode(s), false).unwrap(), s);
        assert_eq!(percent_encode("a b"), "a%20b");
        assert_eq!(percent_encode("-._~Az09"), "-._~Az09");
    }

    #[test]
    fn query_pairs() {
        assert_eq!(pairs("?a=1&b=x%20y&c&&d=").unwrap(), vec![("a".into(), "1".into()), ("b".into(), "x y".into()), ("c".into(), "".into()), ("d".into(), "".into())]);
        assert!(pairs("a=%G1").is_err());
    }
}
