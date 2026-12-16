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

struct Parts {
    scheme: String,
    host: String,
    port: Option<i64>,
    path: String,
    query: String,
    fragment: String,
}

/// `scheme://[user@]host[:port][/path][?query][#fragment]`. The scheme and host are lowercased; user information is
/// dropped; a missing path, query or fragment is "". A relative reference (no `scheme://`) is an `Err`.
fn split_url(u: &str) -> Result<Parts, String> {
    let bad = |why: &str| format!("`{u}` is not a URL: {why}");
    let (scheme, rest) = u.split_once("://").ok_or_else(|| bad("expected scheme://host"))?;
    let mut sc = scheme.chars();
    if !sc.next().is_some_and(|c| c.is_ascii_alphabetic()) || !sc.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return Err(bad("bad scheme"));
    }
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (auth, path) = rest.find('/').map_or((rest, ""), |i| rest.split_at(i));
    let hostport = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
    let (host, port) = if let Some(r) = hostport.strip_prefix('[') {
        let (h, after) = r.split_once(']').ok_or_else(|| bad("unclosed `[`"))?;
        (format!("[{h}]"), after.strip_prefix(':'))
    } else {
        match hostport.split_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (hostport.to_string(), None),
        }
    };
    if host.is_empty() {
        return Err(bad("no host"));
    }
    let port = match port {
        None => None,
        Some(p) if !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()) => Some(p.parse::<i64>().ok().filter(|n| *n <= 65535).ok_or_else(|| bad("port is above 65535"))?),
        Some(_) => return Err(bad("bad port")),
    };
    Ok(Parts { scheme: scheme.to_lowercase(), host: host.to_lowercase(), port, path: path.into(), query: query.into(), fragment: fragment.into() })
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
            "std_query_encode" => match (args.first(), args.get(1)) {
                (Some(Value::List(k)), Some(Value::List(v))) if k.len() == v.len() => {
                    let s = |x: &Value| if let Value::Str(s) = x { percent_encode(s) } else { String::new() };
                    Value::OkV(Box::new(Value::Str(k.iter().zip(v.iter()).map(|(k, v)| format!("{}={}", s(k), s(v))).collect::<Vec<_>>().join("&"))))
                }
                (Some(Value::List(_)), Some(Value::List(_))) => Value::ErrV(Box::new(Value::Str("keys and values differ in length".into()))),
                _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs two lists"))),
            },
            "std_percent_decode" => wrap(percent_decode(text(0)?, false).map(Value::Str)),
            "std_query_get" => wrap(pairs(text(0)?).map(|p| p.into_iter().find(|(k, _)| k == text(1).unwrap_or("")).map_or(Value::NoneV, |(_, v)| Value::SomeV(Box::new(Value::Str(v)))))),
            "std_query_keys" => wrap(pairs(text(0)?).map(|p| Value::list(p.into_iter().map(|(k, _)| Value::Str(k)).collect()))),
            "std_url_scheme" | "std_url_host" | "std_url_port" | "std_url_path" | "std_url_query" | "std_url_fragment" => wrap(split_url(text(0)?).map(|p| match name {
                "std_url_scheme" => Value::Str(p.scheme),
                "std_url_host" => Value::Str(p.host),
                "std_url_port" => p.port.map_or(Value::NoneV, |n| Value::SomeV(Box::new(Value::Int(n)))),
                "std_url_path" => Value::Str(p.path),
                "std_url_query" => Value::Str(p.query),
                _ => Value::Str(p.fragment),
            })),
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
    fn splits_urls() {
        let p = split_url("HTTPS://User:pw@Example.COM:8443/a/b?x=1&y=2#top").unwrap();
        assert_eq!((p.scheme.as_str(), p.host.as_str(), p.port, p.path.as_str(), p.query.as_str(), p.fragment.as_str()), ("https", "example.com", Some(8443), "/a/b", "x=1&y=2", "top"));
        let p = split_url("http://[::1]:80").unwrap();
        assert_eq!((p.host.as_str(), p.port, p.path.as_str()), ("[::1]", Some(80), ""));
        assert_eq!(split_url("http://h?q").unwrap().query, "q");
        for bad in ["/a/b", "http://", "http://h:99999", "http://h:x", "1http://h", "http://[::1", "://h"] {
            assert!(split_url(bad).is_err(), "{bad}");
        }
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
