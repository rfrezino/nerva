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

impl<'a> Interp<'a> {
    pub(super) fn fmtops(&self, name: &str, args: &[Value]) -> R {
        let bad = |what: &str| Ctl::Fail(ErrorKind::Internal, format!("{name} needs {what}"));
        Ok(match (name, args) {
            ("std_fixed", [Value::Dec(m, s), Value::Int(p)]) => match u32::try_from(*p).ok().filter(|p| *p <= 18).and_then(|p| fixed(*m, *s, p)) {
                Some(t) => Value::OkV(Box::new(Value::Str(t))),
                None => Value::ErrV(Box::new(Value::Str(format!("cannot show {} places (0 to 18) or the value is too large", p)))),
            },
            ("std_thousands", [Value::Int(n), Value::Str(sep)]) => Value::Str(group(*n, sep)),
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
    fn grouping() {
        assert_eq!(group(0, ","), "0");
        assert_eq!(group(999, ","), "999");
        assert_eq!(group(1000, ","), "1,000");
        assert_eq!(group(-1234567, " "), "-1 234 567");
        assert_eq!(group(i64::MIN, ","), "-9,223,372,036,854,775,808");
    }
}
