//! Nanosecond spans (the precision of Rust's `Duration`) as `1d2h3m4s500ms` text (RFC-043 `DurationOps`).
use super::*;

const UNITS: [(&str, i64); 7] = [("d", 86_400_000_000_000), ("h", 3_600_000_000_000), ("m", 60_000_000_000), ("s", 1_000_000_000), ("ms", 1_000_000), ("us", 1_000), ("ns", 1)];

fn format(secs: i64) -> String {
    if secs == 0 {
        return "0ns".into();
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
    let bad = || format!("`{t}` is not a duration: expected units d, h, m, s, ms, us, ns in that order, like 1h30m");
    let (neg, body) = t.strip_prefix('-').map_or((false, t), |r| (true, r));
    if body.is_empty() {
        return Err(bad());
    }
    let (mut total, mut next) = (0i64, 0usize);
    let mut rest = body;
    while !rest.is_empty() {
        let d = rest.find(|c: char| !c.is_ascii_digit()).filter(|d| *d > 0).ok_or_else(bad)?;
        let u = rest[d..].find(|c: char| c.is_ascii_digit()).map_or(rest.len(), |e| d + e);
        let i = UNITS.iter().position(|(n, _)| *n == &rest[d..u]).filter(|i| *i >= next).ok_or_else(bad)?;
        let n: i64 = rest[..d].parse().map_err(|_| format!("`{t}` is out of range"))?;
        total = n.checked_mul(UNITS[i].1).and_then(|v| total.checked_add(v)).ok_or_else(|| format!("`{t}` is out of range"))?;
        (next, rest) = (i + 1, &rest[u..]);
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
        assert_eq!(format(0), "0ns");
        assert_eq!(format(90_000_000_000), "1m30s");
        assert_eq!(format(93_784_500_000_000), "1d2h3m4s500ms");
        assert_eq!(format(1_500), "1us500ns");
        assert_eq!(format(-3_600_000_000_000), "-1h");
    }

    #[test]
    fn parses_and_round_trips() {
        assert_eq!(parse("1d2h3m4s"), Ok(93_784_000_000_000));
        assert_eq!(parse("-1h"), Ok(-3_600_000_000_000));
        assert_eq!(parse("250ms"), Ok(250_000_000));
        for n in [0, 1, 999, 1_000, 59_999_999_999, 86_400_000_000_000, 1_234_567_890_123, -42] {
            assert_eq!(parse(&format(n)), Ok(n));
        }
        for bad in ["", "-", "1", "h", "1h1h", "1s1m", "1 h", "1.5h", "1x", "1ms1s"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse("999999999999999999d").is_err());
    }
}
