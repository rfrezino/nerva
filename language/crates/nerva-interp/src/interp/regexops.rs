//! Regular expressions (RFC-043 `RegexOps`) over the Rust `regex` crate: RE2 syntax, linear-time matching, a size limit on
//! compiled patterns, and a small cache so a pattern used in a loop is compiled once.
use super::*;
use regex::{Regex, RegexBuilder};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const CACHE_MAX: usize = 64;

fn compile(p: &str) -> Result<Regex, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Regex>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(r) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(p) {
        return Ok(r.clone());
    }
    let re = RegexBuilder::new(p).size_limit(1 << 20).build().map_err(|e| format!("bad pattern `{p}`: {}", e.to_string().lines().last().unwrap_or("").trim()))?;
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    if c.len() >= CACHE_MAX {
        c.clear();
    }
    c.insert(p.to_string(), re.clone());
    Ok(re)
}

fn strs(it: impl Iterator<Item = String>) -> Value {
    Value::list(it.map(Value::Str).collect())
}

impl<'a> Interp<'a> {
    pub(super) fn regexops(&self, name: &str, a: &[Value]) -> R {
        let text = |i: usize| if let Some(Value::Str(s)) = a.get(i) { Ok(s.as_str()) } else { Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))) };
        let pat = text(0)?;
        match name {
            "std_regex_valid" => return Ok(Value::Bool(compile(pat).is_ok())),
            "std_regex_escape" => return Ok(Value::Str(regex::escape(pat))),
            _ => {}
        }
        let (t, v): (&str, Result<Value, String>) = {
            let t = text(1)?;
            (t, compile(pat).map(|re| match name {
                "std_regex_matches" => Value::Bool(re.is_match(t)),
                "std_regex_find" => re.find(t).map_or(Value::NoneV, |m| Value::SomeV(Box::new(Value::Str(m.as_str().into())))),
                "std_regex_find_all" => strs(re.find_iter(t).map(|m| m.as_str().to_string())),
                "std_regex_split" => strs(re.split(t).map(String::from)),
                "std_regex_captures" => re.captures(t).map_or(Value::NoneV, |c| Value::SomeV(Box::new(strs(c.iter().map(|g| g.map_or(String::new(), |g| g.as_str().to_string())))))),
                _ => Value::Str(String::new()),
            }))
        };
        if name == "std_regex_replace" {
            let rep = text(2)?;
            return Ok(wrap(compile(pat).map(|re| Value::Str(re.replace_all(t, rep).into_owned()))));
        }
        Ok(wrap(v))
    }
}

fn wrap(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => Value::OkV(Box::new(v)),
        Err(e) => Value::ErrV(Box::new(Value::Str(e))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_and_reports_bad_patterns() {
        assert!(compile("a+b").is_ok());
        assert!(compile("(").is_err());
        assert!(compile("(?=x)").is_err()); // no look-around
        assert!(compile(r"(a)\1").is_err()); // no backreferences
    }

    #[test]
    fn a_big_pattern_is_refused_not_slow() {
        assert!(compile("(((a{100}){100}){100})").is_err());
    }

    #[test]
    fn linear_time_on_a_classic_blowup() {
        let re = compile("(a*)*b").unwrap();
        assert!(!re.is_match(&"a".repeat(50_000)));
    }
}
