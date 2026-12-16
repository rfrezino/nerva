//! Number formatting (RFC-043): fixed decimal places and digit grouping. Rounding is half away from zero.
use super::*;

/// `m` with `s` decimal places, shown with exactly `places` places.
fn fixed(m: i128, s: u32, places: u32) -> Option<String> {
    let scaled = if s <= places {
        m.checked_mul(10i128.checked_pow(places - s)?)?
    } else {
        let div = 10i128.checked_pow(s - places)?;
        let (q, r) = (m / div, (m % div).abs());
        if r * 2 >= div { q + m.signum() } else { q }
    };
    let digits = format!("{:0>width$}", scaled.unsigned_abs(), width = places as usize + 1);
    let (int, frac) = digits.split_at(digits.len() - places as usize);
    let sign = if scaled < 0 { "-" } else { "" };
    Some(if places == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") })
}

fn group(n: i64, sep: &str) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// IEC units with one decimal (`1536` is `1.5 KiB`); under 1024 it is whole bytes (`512 B`).
fn bytes(n: i64) -> String {
    const U: [&str; 7] = ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB", "ZiB"];
    let a = n.unsigned_abs() as u128;
    if a < 1024 {
        return format!("{n} B");
    }
    let (mut i, mut div) = (0, 1024u128);
    while i + 1 < 6 && a >= div * 1024 {
        div *= 1024;
        i += 1;
    }
    let tenths = (a * 10 + div / 2) / div; // half up, in tenths of the unit
    let (t, i) = if tenths >= 10240 && i + 1 < 6 { ((a * 10 + div * 1024 / 2) / (div * 1024), i + 1) } else { (tenths, i) };
    format!("{}{}.{} {}", if n < 0 { "-" } else { "" }, t / 10, t % 10, U[i])
}

fn ordinal(n: i64) -> String {
    let m = n.unsigned_abs();
    let s = match (m % 100, m % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{s}")
}

/// `part` of `whole` as a percentage with `places` places (0 to 6), half away from zero.
fn percent(part: i64, whole: i64, places: u32) -> Option<String> {
    let scale = 10i128.checked_pow(places)?;
    let num = i128::from(part) * 100 * scale;
    let den = i128::from(whole);
    let (q, r) = (num / den, (num % den).abs());
    let q = if r * 2 >= den.abs() { q + (num.signum() * den.signum()) } else { q };
    let digits = format!("{:0>width$}", q.unsigned_abs(), width = places as usize + 1);
    let (int, frac) = digits.split_at(digits.len() - places as usize);
    let sign = if q < 0 { "-" } else { "" };
    Some(if places == 0 { format!("{sign}{int}%") } else { format!("{sign}{int}.{frac}%") })
}

impl<'a> Interp<'a> {
    pub(super) fn fmtops(&self, name: &str, args: &[Value]) -> R {
        let bad = |what: &str| Ctl::Fail(ErrorKind::Internal, format!("{name} needs {what}"));
        Ok(match (name, args) {
            ("std_fixed", [Value::Dec(m, s), Value::Int(p)]) => match u32::try_from(*p).ok().filter(|p| *p <= 18).and_then(|p| fixed(*m, *s, p)) {
                Some(t) => Value::OkV(Box::new(Value::Str(t))),
                None => Value::ErrV(Box::new(Value::Str(format!("cannot show {} places (0 to 18) or the value is too large", p)))),
            },
            ("std_thousands", [Value::Int(n), Value::Str(sep)]) => Value::Str(group(*n, sep)),
            ("std_bytes", [Value::Int(n)]) => Value::Str(bytes(*n)),
            ("std_ordinal", [Value::Int(n)]) => Value::Str(ordinal(*n)),
            ("std_percent", [Value::Int(p), Value::Int(w), Value::Int(pl)]) => match (*w != 0, u32::try_from(*pl).ok().filter(|p| *p <= 6)) {
                (true, Some(pl)) => Value::OkV(Box::new(Value::Str(percent(*p, *w, pl).unwrap_or_default()))),
                (false, _) => Value::ErrV(Box::new(Value::Str("the whole is zero".into()))),
                _ => Value::ErrV(Box::new(Value::Str(format!("cannot show {pl} places (0 to 6)")))),
            },
            ("std_fixed", _) => return Err(bad("a decimal and an integer")),
            _ => return Err(bad("an integer and text")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_rounds_half_away_from_zero() {
        assert_eq!(fixed(125, 2, 1).unwrap(), "1.3");
        assert_eq!(fixed(-125, 2, 1).unwrap(), "-1.3");
        assert_eq!(fixed(124, 2, 1).unwrap(), "1.2");
        assert_eq!(fixed(5, 0, 2).unwrap(), "5.00");
        assert_eq!(fixed(1, 3, 0).unwrap(), "0");
        assert_eq!(fixed(-4, 1, 0).unwrap(), "0");
        assert_eq!(fixed(995, 2, 1).unwrap(), "10.0");
        assert_eq!(fixed(-5, 2, 2).unwrap(), "-0.05");
    }

    #[test]
    fn bytes_ordinals_percent() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1024), "1.0 KiB");
        assert_eq!(bytes(1536), "1.5 KiB");
        assert_eq!(bytes(1048576), "1.0 MiB");
        assert_eq!(bytes(-1536), "-1.5 KiB");
        assert_eq!(bytes(1048575), "1.0 MiB"); // rounds up to the next unit
        assert!(bytes(i64::MAX).ends_with("EiB"));
        for (n, s) in [(1, "1st"), (2, "2nd"), (3, "3rd"), (4, "4th"), (11, "11th"), (12, "12th"), (13, "13th"), (21, "21st"), (102, "102nd"), (111, "111th"), (-1, "-1st")] {
            assert_eq!(ordinal(n), s);
        }
        assert_eq!(percent(1, 8, 1).unwrap(), "12.5%");
        assert_eq!(percent(1, 3, 2).unwrap(), "33.33%");
        assert_eq!(percent(2, 3, 0).unwrap(), "67%");
        assert_eq!(percent(-1, 8, 1).unwrap(), "-12.5%");
        assert_eq!(percent(1, -8, 1).unwrap(), "-12.5%");
        assert_eq!(percent(0, 5, 0).unwrap(), "0%");
    }

    #[test]
    fn grouping() {
        assert_eq!(group(0, ","), "0");
        assert_eq!(group(999, ","), "999");
        assert_eq!(group(1000, ","), "1,000");
        assert_eq!(group(-1234567, " "), "-1 234 567");
        assert_eq!(group(i64::MIN, ","), "-9,223,372,036,854,775,808");
    }
}
