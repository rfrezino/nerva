//! Whole-second spans as `1d2h3m4s` text (RFC-043 `DurationOps`).
use super::*;

const UNITS: [(char, i64); 4] = [('d', 86400), ('h', 3600), ('m', 60), ('s', 1)];

fn format(secs: i64) -> String {
    if secs == 0 {
        return "0s".into();
    }
    let mut rest = secs.unsigned_abs();
    let mut out = if secs < 0 { "-".to_string() } else { String::new() };
    for (u, n) in UNITS {
        let n = n as u64;
        if rest >= n {
            out.push_str(&format!("{}{u}", rest / n));
            rest %= n;
        }
    }
    out
}

fn parse(t: &str) -> Result<i64, String> {
    let bad = || format!("`{t}` is not a duration: expected units d, h, m, s in that order, like 1h30m");
    let (neg, body) = t.strip_prefix('-').map_or((false, t), |r| (true, r));
    if body.is_empty() {
        return Err(bad());
    }
    let (mut total, mut next, mut digits) = (0i64, 0usize, String::new());
    for c in body.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        let Some(i) = UNITS.iter().position(|(u, _)| *u == c).filter(|i| *i >= next && !digits.is_empty()) else { return Err(bad()) };
        let n: i64 = digits.parse().map_err(|_| format!("`{t}` is out of range"))?;
        total = n.checked_mul(UNITS[i].1).and_then(|v| total.checked_add(v)).ok_or_else(|| format!("`{t}` is out of range"))?;
        (next, digits) = (i + 1, String::new());
    }
    if !digits.is_empty() {
        return Err(bad());
    }
    Ok(if neg { -total } else { total })
}

impl<'a> Interp<'a> {
    pub(super) fn durations(&self, name: &str, a: &[Value]) -> R {
        match (name, a) {
            ("std_duration_format", [Value::Int(n)]) => Ok(Value::Str(format(*n))),
            ("std_duration_parse", [Value::Str(t)]) => Ok(match parse(t) {
                Ok(n) => Value::OkV(Box::new(Value::Int(n))),
                Err(m) => Value::ErrV(Box::new(Value::Str(m))),
            }),
            _ => Err(Ctl::Fail(ErrorKind::Internal, format!("{name}: wrong arguments"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format(0), "0s");
        assert_eq!(format(90), "1m30s");
        assert_eq!(format(93784), "1d2h3m4s");
        assert_eq!(format(-3600), "-1h");
    }

    #[test]
    fn parses_and_round_trips() {
        assert_eq!(parse("1d2h3m4s"), Ok(93784));
        assert_eq!(parse("-1h"), Ok(-3600));
        assert_eq!(parse("90s"), Ok(90));
        for n in [0, 1, 59, 60, 3599, 86400, 1234567, -42] {
            assert_eq!(parse(&format(n)), Ok(n));
        }
        for bad in ["", "-", "1", "h", "1h1h", "1m1h", "1 h", "1.5h", "1x"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse("999999999999999999d").is_err());
    }
}
