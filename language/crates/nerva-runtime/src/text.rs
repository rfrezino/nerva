//! Pure text, integer and list built-ins (no capability). A character is a Unicode scalar value;
//! `text_bytes` gives the UTF-8 length. Out-of-range positions are clamped, never an error.
use crate::prelude::*;

fn s<'a>(v: &'a Value, f: &str) -> Result<&'a str, RtError> {
    if let Value::Str(t) = v { Ok(t) } else { Err(RtError::new(ErrorKind::Internal, format!("{f} needs text"))) }
}
fn n(v: &Value, f: &str) -> Result<i64, RtError> {
    if let Value::Int(i) = v { Ok(*i) } else { Err(RtError::new(ErrorKind::Internal, format!("{f} needs an integer"))) }
}
fn l<'a>(v: &'a Value, f: &str) -> Result<&'a Vec<Value>, RtError> {
    if let Value::List(x) = v { Ok(x) } else { Err(RtError::new(ErrorKind::Internal, format!("{f} needs a list"))) }
}
fn st(x: impl Into<String>) -> R {
    Ok(Value::Str(x.into()))
}
fn int(x: usize) -> R {
    Ok(Value::Int(x as i64))
}
fn checked(r: Option<i64>, what: &str) -> R {
    Ok(match r {
        Some(v) => Value::OkV(Box::new(Value::Int(v))),
        None => Value::ErrV(Box::new(Value::Str(what.into()))),
    })
}
fn window(len: usize, start: i64, count: i64) -> std::ops::Range<usize> {
    let a = start.clamp(0, len as i64) as usize;
    a..(a as i64).saturating_add(count.max(0)).min(len as i64) as usize
}

/// The leading number of a line as `sort -n` reads it: blanks, an optional sign, digits, an optional fraction;
/// anything else counts as 0. Shortcut: no exponents, no thousands separators.
fn leading_number(line: &str) -> f64 {
    let t = line.trim_start();
    let end = t.char_indices().take_while(|(i, c)| c.is_ascii_digit() || *c == '.' || (*i == 0 && (*c == '-' || *c == '+'))).last().map_or(0, |(i, c)| i + c.len_utf8());
    (1..=end).rev().find_map(|n| t.get(..n).and_then(|p| p.parse::<f64>().ok())).unwrap_or(0.0)
}

/// `None` when `name` is not one of these built-ins.
pub fn pure(name: &str, a: &[Value]) -> Option<R> {
    Some(match name {
        "length" => s(&a[0], name).and_then(|t| int(t.chars().count())),
        "std_text_bytes" => s(&a[0], name).and_then(|t| int(t.len())),
        "std_trim" => s(&a[0], name).and_then(|t| st(t.trim())),
        "std_upper" => s(&a[0], name).and_then(|t| st(t.to_uppercase())),
        "std_lower" => s(&a[0], name).and_then(|t| st(t.to_lowercase())),
        "std_ends_with" => (|| Ok(Value::Bool(s(&a[0], name)?.ends_with(s(&a[1], name)?))))(),
        "std_contains_text" => (|| Ok(Value::Bool(s(&a[0], name)?.contains(s(&a[1], name)?))))(),
        "std_find" => (|| {
            let (t, p) = (s(&a[0], name)?, s(&a[1], name)?);
            Ok(t.find(p).map_or(Value::NoneV, |b| Value::SomeV(Box::new(Value::Int(t[..b].chars().count() as i64)))))
        })(),
        "std_substring" => (|| {
            let t = s(&a[0], name)?;
            let w = window(t.chars().count(), n(&a[1], name)?, n(&a[2], name)?);
            st(t.chars().skip(w.start).take(w.len()).collect::<String>())
        })(),
        "std_replace" => (|| st(s(&a[0], name)?.replace(s(&a[1], name)?, s(&a[2], name)?)))(),
        "std_chars" => s(&a[0], name).map(|t| Value::list(t.chars().map(|c| Value::Str(c.to_string())).collect())),
        "std_repeat" => (|| st(s(&a[0], name)?.repeat(n(&a[1], name)?.max(0) as usize)))(),
        "std_parse_int" => (|| {
            let (t, lo, hi) = (s(&a[0], name)?, n(&a[1], name)?, n(&a[2], name)?);
            let digits = t.strip_prefix(['-', '+']).unwrap_or(t);
            let v = if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) { None } else { t.parse::<i64>().ok() };
            Ok(match v {
                Some(v) if (lo..=hi).contains(&v) => Value::OkV(Box::new(Value::Int(v))),
                Some(_) => Value::ErrV(Box::new(Value::Str(format!("`{t}` is out of range {lo} to {hi}")))),
                None => Value::ErrV(Box::new(Value::Str(format!("`{t}` is not an integer")))),
            })
        })(),
        "std_text_before" | "std_text_after" => (|| {
            let (t, p) = (s(&a[0], name)?, s(&a[1], name)?);
            Ok(match t.split_once(p) {
                Some((b, r)) if !p.is_empty() => Value::SomeV(Box::new(Value::Str(if name == "std_text_before" { b } else { r }.into()))),
                _ => Value::NoneV,
            })
        })(),
        "std_pad_left" => (|| {
            let (t, w, f) = (s(&a[0], name)?, n(&a[1], name)?, s(&a[2], name)?);
            let fill = f.chars().next().unwrap_or(' ');
            let missing = (w.max(0) as usize).saturating_sub(t.chars().count());
            st(format!("{}{t}", std::iter::repeat(fill).take(missing).collect::<String>()))
        })(),
        "std_pad_right" => (|| {
            let (t, w, f) = (s(&a[0], name)?, n(&a[1], name)?, s(&a[2], name)?);
            let fill = f.chars().next().unwrap_or(' ');
            let missing = (w.max(0) as usize).saturating_sub(t.chars().count());
            st(format!("{t}{}", std::iter::repeat(fill).take(missing).collect::<String>()))
        })(),
        "std_truncate" => (|| {
            let (t, w) = (s(&a[0], name)?, n(&a[1], name)?);
            st(t.chars().take(w.max(0) as usize).collect::<String>())
        })(),
        "std_eq_ignore_case" => (|| Ok(Value::Bool(s(&a[0], name)?.to_lowercase() == s(&a[1], name)?.to_lowercase())))(),
        "std_last_index_of" => (|| {
            let (t, p) = (s(&a[0], name)?, s(&a[1], name)?);
            Ok(t.rfind(p).map_or(Value::NoneV, |b| Value::SomeV(Box::new(Value::Int(t[..b].chars().count() as i64)))))
        })(),
        "std_path_parent" => (|| {
            let p = s(&a[0], name)?;
            let t = if p.len() > 1 { p.trim_end_matches('/') } else { p };
            st(match t.rfind('/') {
                None => "",
                Some(0) => "/",
                Some(i) => t[..i].trim_end_matches('/'),
            })
        })(),
        "std_path_file_name" => (|| st(s(&a[0], name)?.trim_end_matches('/').rsplit('/').next().unwrap_or("")))(),
        "std_path_extension" => (|| {
            let f = s(&a[0], name)?.trim_end_matches('/').rsplit('/').next().unwrap_or("");
            Ok(match f.rfind('.') {
                Some(i) if i > 0 && i + 1 < f.len() => Value::SomeV(Box::new(Value::Str(f[i + 1..].into()))),
                _ => Value::NoneV,
            })
        })(),
        "std_path_normalize" => (|| {
            let p = s(&a[0], name)?;
            let abs = p.starts_with('/');
            let mut out: Vec<&str> = vec![];
            for seg in p.split('/').filter(|x| !x.is_empty() && *x != ".") {
                if seg == ".." && out.last().is_some_and(|l| *l != "..") {
                    out.pop();
                } else if seg != ".." || !abs {
                    out.push(seg);
                }
            }
            let j = out.join("/");
            st(if abs { format!("/{j}") } else if j.is_empty() { ".".into() } else { j })
        })(),
        "std_text_strip_prefix" | "std_text_strip_suffix" => (|| {
            let (t, x) = (s(&a[0], name)?, s(&a[1], name)?);
            let r = if name == "std_text_strip_prefix" { t.strip_prefix(x) } else { t.strip_suffix(x) };
            Ok(r.map_or(Value::NoneV, |r| Value::SomeV(Box::new(Value::Str(r.into())))))
        })(),
        "std_text_count" => (|| {
            let (t, x) = (s(&a[0], name)?, s(&a[1], name)?);
            Ok(Value::Int(if x.is_empty() { 0 } else { t.matches(x).count() as i64 }))
        })(),
        "std_text_lines" => (|| {
            let t = s(&a[0], name)?;
            Ok(Value::list(t.lines().map(|l| Value::Str(l.into())).collect()))
        })(),
        "std_text_words" => (|| Ok(Value::list(s(&a[0], name)?.split_whitespace().map(|w| Value::Str(w.into())).collect())))(),
        "std_text_title_case" => (|| {
            let mut start = true;
            st(s(&a[0], name)?
                .chars()
                .map(|c| {
                    let out: String = if start { c.to_uppercase().collect() } else { c.to_lowercase().collect() };
                    start = c.is_whitespace();
                    out
                })
                .collect::<String>())
        })(),
        "std_text_replace_first" => (|| {
            let (t, from, to) = (s(&a[0], name)?, s(&a[1], name)?, s(&a[2], name)?);
            st(if from.is_empty() { t.to_string() } else { t.replacen(from, to, 1) })
        })(),
        "std_text_parse_bool" => s(&a[0], name).map(|t| match t.to_ascii_lowercase().as_str() {
            "true" => Value::OkV(Box::new(Value::Bool(true))),
            "false" => Value::OkV(Box::new(Value::Bool(false))),
            _ => Value::ErrV(Box::new(Value::Str(format!("`{t}` is not true or false")))),
        }),
        "std_text_is_blank" => (|| Ok(Value::Bool(s(&a[0], name)?.chars().all(char::is_whitespace))))(),
        "std_path_join" => (|| {
            let (x, y) = (s(&a[0], name)?, s(&a[1], name)?);
            st(if y.starts_with('/') { y.to_string() } else if x.is_empty() { y.to_string() } else { format!("{}/{y}", x.trim_end_matches('/')) })
        })(),
        "crc32" => s(&a[0], name).map(|t| Value::Int(i64::from(crc32fast::hash(t.as_bytes())))),
        "bit_and" => (|| Ok(Value::Int(n(&a[0], name)? & n(&a[1], name)?)))(),
        "bit_or" => (|| Ok(Value::Int(n(&a[0], name)? | n(&a[1], name)?)))(),
        "bit_xor" => (|| Ok(Value::Int(n(&a[0], name)? ^ n(&a[1], name)?)))(),
        "shift_left" | "shift_right" => (|| {
            let (x, c) = (n(&a[0], name)?, n(&a[1], name)?);
            if !(0..=62).contains(&c) {
                return Err(RtError::new(ErrorKind::Overflow, "shift count out of range".into()));
            }
            if name == "shift_right" {
                return Ok(Value::Int(x >> c));
            }
            let y = x << c;
            if y >> c != x {
                return Err(RtError::new(ErrorKind::Overflow, "integer overflow".into()));
            }
            Ok(Value::Int(y))
        })(),
        "std_char_code" => s(&a[0], name).map(|t| Value::Int(t.chars().next().map_or(0, |c| c as i64))),
        "std_char_from" => n(&a[0], name).map(|c| Value::Str(u32::try_from(c).ok().and_then(char::from_u32).map(String::from).unwrap_or_default())),
        // `tr`: `to` is padded with its last character when shorter than `from`
        "std_translate" => (|| {
            let (t, from, to) = (s(&a[0], name)?, s(&a[1], name)?, s(&a[2], name)?);
            let (from, to): (Vec<char>, Vec<char>) = (from.chars().collect(), to.chars().collect());
            st(t.chars().map(|c| from.iter().rposition(|f| *f == c).map_or(c, |i| to.get(i).or(to.last()).copied().unwrap_or(c))).collect::<String>())
        })(),
        "std_delete_chars" => (|| {
            let (t, set) = (s(&a[0], name)?, s(&a[1], name)?);
            st(t.chars().filter(|c| !set.contains(*c)).collect::<String>())
        })(),
        "std_squeeze_chars" => (|| {
            let (t, set) = (s(&a[0], name)?, s(&a[1], name)?);
            let mut out = String::new();
            let mut last = None;
            for c in t.chars() {
                if !(set.contains(c) && last == Some(c)) {
                    out.push(c);
                }
                last = Some(c);
            }
            st(out)
        })(),
        // `paste`: line k of `a` and of `b` joined by `sep`; the shorter list counts as empty lines
        "std_zip_text" => (|| {
            let (x, y, sep) = (l(&a[0], name)?, l(&a[1], name)?, s(&a[2], name)?);
            let at = |v: &Vec<Value>, i: usize| if let Some(Value::Str(t)) = v.get(i) { t.clone() } else { String::new() };
            Ok(Value::list((0..x.len().max(y.len())).map(|i| Value::Str(format!("{}{sep}{}", at(x, i), at(y, i)))).collect()))
        })(),
        // `sort`: stable; ties on the key fall back to the whole line unless `unique`, which keeps the first of equal keys
        "std_sort_lines" => (|| {
            let (x, flags) = (l(&a[0], name)?, [&a[1], &a[2], &a[3]].map(|v| matches!(v, Value::Bool(true))));
            let [numeric, fold, unique] = flags;
            let mut lines: Vec<String> = x.iter().map(|v| s(v, name).map(String::from)).collect::<Result<_, _>>()?;
            let cmp_key = |p: &String, q: &String| {
                if numeric {
                    leading_number(p).total_cmp(&leading_number(q))
                } else if fold {
                    p.to_uppercase().cmp(&q.to_uppercase())
                } else {
                    p.cmp(q)
                }
            };
            lines.sort_by(|p, q| cmp_key(p, q).then_with(|| if unique { std::cmp::Ordering::Equal } else { p.cmp(q) }));
            if unique {
                lines.dedup_by(|q, p| cmp_key(p, q).is_eq());
            }
            Ok(Value::list(lines.into_iter().map(Value::Str).collect()))
        })(),
        // `ls`: names without those starting with `prefix` (the hidden files for `.`)
        "std_reject_prefix" => (|| {
            let (x, p) = (l(&a[0], name)?, s(&a[1], name)?);
            Ok(Value::list(x.iter().filter(|v| !matches!(v, Value::Str(t) if t.starts_with(p))).cloned().collect()))
        })(),
        "std_compare" => (|| Ok(Value::Int(s(&a[0], name)?.cmp(s(&a[1], name)?) as i64)))(),
        "div" => (|| checked(n(&a[0], name)?.checked_div(n(&a[1], name)?), "division by zero or overflow"))(),
        "rem" => (|| checked(n(&a[0], name)?.checked_rem(n(&a[1], name)?), "division by zero or overflow"))(),
        "abs" => n(&a[0], name).and_then(|x| x.checked_abs().map(Value::Int).ok_or_else(|| RtError::new(ErrorKind::Overflow, "integer overflow".into()))),
        "min" => (|| Ok(Value::Int(n(&a[0], name)?.min(n(&a[1], name)?))))(),
        "max" => (|| Ok(Value::Int(n(&a[0], name)?.max(n(&a[1], name)?))))(),
        "append" => l(&a[0], name).map(|x| Value::list(x.iter().cloned().chain([a[1].clone()]).collect())),
        "concat" => (|| Ok(Value::list(l(&a[0], name)?.iter().chain(l(&a[1], name)?).cloned().collect())))(),
        "get" => (|| {
            let (x, i) = (l(&a[0], name)?, n(&a[1], name)?);
            Ok(usize::try_from(i).ok().and_then(|i| x.get(i)).map_or(Value::NoneV, |v| Value::SomeV(Box::new(v.clone()))))
        })(),
        "slice" => (|| {
            let x = l(&a[0], name)?;
            Ok(Value::list(x[window(x.len(), n(&a[1], name)?, n(&a[2], name)?)].to_vec()))
        })(),
        "reverse" => l(&a[0], name).map(|x| Value::list(x.iter().rev().cloned().collect())),
        "std_sort_text" => (|| {
            let mut x: Vec<String> = l(&a[0], name)?.iter().map(|v| s(v, name).map(String::from)).collect::<Result<_, _>>()?;
            x.sort();
            Ok(Value::list(x.into_iter().map(Value::Str).collect()))
        })(),
        "std_sort_integer" => (|| {
            let mut x: Vec<i64> = l(&a[0], name)?.iter().map(|v| n(v, name)).collect::<Result<_, _>>()?;
            x.sort();
            Ok(Value::list(x.into_iter().map(Value::Int).collect()))
        })(),
        _ => return None,
    })
}
