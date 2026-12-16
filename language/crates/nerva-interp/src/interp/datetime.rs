//! Calendar dates (RFC-043): a date is ISO text `YYYY-MM-DD` (years 1 to 9999, proleptic Gregorian, UTC).
//! Text compares in date order, so `compare(a, b)` orders dates. Days are counted from 1970-01-01.
use super::*;

fn ok(v: Value) -> R {
    Ok(Value::OkV(Box::new(v)))
}
fn err(msg: String) -> R {
    Ok(Value::ErrV(Box::new(Value::Str(msg))))
}

fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
fn month_days(y: i64, m: i64) -> i64 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn valid(y: i64, m: i64, d: i64) -> bool {
    (1..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= month_days(y, m)
}

/// Days since 1970-01-01 (Howard Hinnant's civil-from-days, inverted).
fn to_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn parse(t: &str) -> Option<(i64, i64, i64)> {
    let b = t.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return None;
    }
    let (y, m, d) = (t[0..4].parse().ok()?, t[5..7].parse().ok()?, t[8..10].parse().ok()?);
    valid(y, m, d).then_some((y, m, d))
}

/// `YYYY-MM-DDTHH:MM:SSZ` only (UTC, no offsets, no fractions, no leap seconds) as seconds since the epoch.
fn parse_timestamp(t: &str) -> Option<i64> {
    let b = t.as_bytes();
    if b.len() != 20 || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' || !t.is_ascii() {
        return None;
    }
    let (y, m, d) = parse(&t[..10])?;
    let num = |r: std::ops::Range<usize>| if t[r.clone()].bytes().all(|c| c.is_ascii_digit()) { t[r].parse::<i64>().ok() } else { None };
    let (h, mi, s) = (num(11..13)?, num(14..16)?, num(17..19)?);
    (h < 24 && mi < 60 && s < 60).then(|| to_days(y, m, d) * 86400 + h * 3600 + mi * 60 + s)
}

fn format_ts(secs: i64) -> Option<String> {
    let (y, m, d) = from_days(secs.div_euclid(86400));
    let t = secs.rem_euclid(86400);
    valid(y, m, d).then(|| format!("{}T{:02}:{:02}:{:02}Z", fmt(y, m, d), t / 3600, t % 3600 / 60, t % 60))
}

fn weekday(y: i64, m: i64, d: i64) -> i64 {
    (to_days(y, m, d) + 3).rem_euclid(7) + 1
}

fn weeks_in_year(y: i64) -> i64 {
    let p = |y: i64| (y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400)).rem_euclid(7);
    if p(y) == 4 || p(y - 1) == 3 { 53 } else { 52 }
}

/// ISO 8601 week number (the week with the year's first Thursday is week 1).
fn iso_week(y: i64, m: i64, d: i64) -> i64 {
    let doy = to_days(y, m, d) - to_days(y, 1, 1) + 1;
    let w = (doy - weekday(y, m, d) + 10) / 7;
    if w < 1 { weeks_in_year(y - 1) } else if w > weeks_in_year(y) { 1 } else { w }
}

/// `Z` or `+HH:MM` / `-HH:MM` (hours 00 to 23, minutes 00 to 59) as seconds east of UTC.
fn parse_offset(t: &str) -> Option<i64> {
    if t == "Z" {
        return Some(0);
    }
    let b = t.as_bytes();
    if b.len() != 6 || !(b[0] == b'+' || b[0] == b'-') || b[3] != b':' || !t.is_ascii() || !t[1..3].bytes().chain(t[4..6].bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (h, m): (i64, i64) = (t[1..3].parse().ok()?, t[4..6].parse().ok()?);
    (h < 24 && m < 60).then(|| (if b[0] == b'-' { -1 } else { 1 }) * (h * 3600 + m * 60))
}

fn format_offset(off: i64) -> Option<String> {
    (off.abs() < 86400 && off % 60 == 0).then(|| format!("{}{:02}:{:02}", if off < 0 { '-' } else { '+' }, off.abs() / 3600, off.abs() % 3600 / 60))
}

/// RFC 3339 `YYYY-MM-DDTHH:MM:SS` followed by `Z` or an offset, as seconds since the epoch (no fractions).
fn parse_rfc3339(t: &str) -> Option<i64> {
    if t.len() < 20 || !t.is_ascii() {
        return None;
    }
    let (body, off) = t.split_at(19);
    Some(parse_timestamp(&format!("{body}Z"))? - parse_offset(off)?)
}

fn fmt(y: i64, m: i64, d: i64) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

fn bad(t: &str) -> String {
    format!("invalid date `{t}`: expected a real calendar date as YYYY-MM-DD")
}

impl<'a> Interp<'a> {
    pub(super) fn datetime(&self, name: &str, args: &[Value]) -> R {
        let int = |i: usize| if let Some(Value::Int(n)) = args.get(i) { Ok(*n) } else { Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs an integer"))) };
        let text = |i: usize| if let Some(Value::Str(s)) = args.get(i) { Ok(s.as_str()) } else { Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))) };
        match name {
            "std_date_valid" => Ok(Value::Bool(parse(text(0)?).is_some())),
            "std_date_make" => {
                let (y, m, d) = (int(0)?, int(1)?, int(2)?);
                if valid(y, m, d) { ok(Value::Str(fmt(y, m, d))) } else { err(format!("invalid date {y}-{m}-{d}")) }
            }
            "std_date_year" | "std_date_month" | "std_date_day" | "std_date_weekday" => {
                let Some((y, m, d)) = parse(text(0)?) else { return err(bad(text(0)?)) };
                ok(Value::Int(match name {
                    "std_date_year" => y,
                    "std_date_month" => m,
                    "std_date_day" => d,
                    _ => (to_days(y, m, d) + 3).rem_euclid(7) + 1, // 1970-01-01 was a Thursday; 1 is Monday, 7 is Sunday
                }))
            }
            "std_date_add_days" => {
                let Some((y, m, d)) = parse(text(0)?) else { return err(bad(text(0)?)) };
                let days = to_days(y, m, d).checked_add(int(1)?);
                match days.map(from_days) {
                    Some((y, m, d)) if valid(y, m, d) => ok(Value::Str(fmt(y, m, d))),
                    _ => err(format!("date out of range: {} plus {} days", text(0)?, int(1)?)),
                }
            }
            "std_date_diff_days" => match (parse(text(0)?), parse(text(1)?)) {
                (Some(a), Some(b)) => ok(Value::Int(to_days(b.0, b.1, b.2) - to_days(a.0, a.1, a.2))),
                (None, _) => err(bad(text(0)?)),
                _ => err(bad(text(1)?)),
            },
            "std_date_from_unix" => {
                let (y, m, d) = from_days(int(0)?.div_euclid(86400));
                if valid(y, m, d) { ok(Value::Str(fmt(y, m, d))) } else { err(format!("timestamp {} is out of range", int(0)?)) }
            }
            "std_date_is_leap" => Ok(Value::Bool(leap(int(0)?))),
            "std_date_days_in_month" => {
                let (y, m) = (int(0)?, int(1)?);
                if (1..=9999).contains(&y) && (1..=12).contains(&m) { ok(Value::Int(month_days(y, m))) } else { err(format!("invalid month {y}-{m}")) }
            }
            "std_date_end_of_month" => {
                let Some((y, m, _)) = parse(text(0)?) else { return err(bad(text(0)?)) };
                ok(Value::Str(fmt(y, m, month_days(y, m))))
            }
            // the day stops at the end of a shorter month: January 31 plus one month is February 28 or 29
            "std_date_add_months" => {
                let Some((y, m, d)) = parse(text(0)?) else { return err(bad(text(0)?)) };
                let n = int(1)?;
                let idx = y.checked_mul(12).and_then(|v| v.checked_add(m - 1)).and_then(|v| v.checked_add(n));
                match idx.map(|i| (i.div_euclid(12), i.rem_euclid(12) + 1)) {
                    Some((ny, nm)) if (1..=9999).contains(&ny) => ok(Value::Str(fmt(ny, nm, d.min(month_days(ny, nm))))),
                    _ => err(format!("date out of range: {} plus {} months", text(0)?, int(1)?)),
                }
            }
            "std_date_day_of_year" | "std_date_quarter" | "std_date_start_of_month" | "std_date_months_between" => {
                let Some((y, m, d)) = parse(text(0)?) else { return err(bad(text(0)?)) };
                match name {
                    "std_date_day_of_year" => ok(Value::Int(to_days(y, m, d) - to_days(y, 1, 1) + 1)),
                    "std_date_quarter" => ok(Value::Int((m - 1) / 3 + 1)),
                    "std_date_start_of_month" => ok(Value::Str(fmt(y, m, 1))),
                    _ => {
                        let Some((y2, m2, d2)) = parse(text(1)?) else { return err(bad(text(1)?)) };
                        let n = (y2 - y) * 12 + (m2 - m);
                        ok(Value::Int(if n > 0 && d2 < d { n - 1 } else if n < 0 && d2 > d { n + 1 } else { n }))
                    }
                }
            }
            "std_date_is_weekend" | "std_date_iso_week" => {
                let Some((y, m, d)) = parse(text(0)?) else { return err(bad(text(0)?)) };
                if name == "std_date_is_weekend" { ok(Value::Bool(weekday(y, m, d) >= 6)) } else { ok(Value::Int(iso_week(y, m, d))) }
            }
            // Monday to Friday count; from a weekend, one business day later is the next Monday. 0 gives the date back.
            "std_date_add_business_days" => {
                let Some((y, m, d)) = parse(text(0)?) else { return err(bad(text(0)?)) };
                let n = int(1)?;
                if n.abs() > 100_000 {
                    return err(format!("{n} business days is more than 100000"));
                }
                let (mut days, mut left, step) = (to_days(y, m, d), n.abs(), n.signum());
                while left > 0 {
                    days += step;
                    if (days + 3).rem_euclid(7) + 1 < 6 {
                        left -= 1;
                    }
                }
                let (y, m, d) = from_days(days);
                if valid(y, m, d) { ok(Value::Str(fmt(y, m, d))) } else { err(format!("date out of range: {} plus {n} business days", text(0)?)) }
            }
            "std_offset_parse" => match parse_offset(text(0)?) {
                Some(s) => ok(Value::Int(s)),
                None => err(format!("invalid offset `{}`: expected Z or +HH:MM", text(0)?)),
            },
            "std_offset_format" => match format_offset(int(0)?) {
                Some(t) => ok(Value::Str(t)),
                None => err(format!("offset {} seconds is not a whole minute within 24 hours", int(0)?)),
            },
            "std_rfc3339_parse" => match parse_rfc3339(text(0)?) {
                Some(s) => ok(Value::Int(s)),
                None => err(format!("invalid timestamp `{}`: expected YYYY-MM-DDTHH:MM:SS followed by Z or +HH:MM", text(0)?)),
            },
            "std_rfc3339_format" | "std_local_date" | "std_local_time" => {
                let (secs, off) = (int(0)?, int(1)?);
                let Some(o) = format_offset(off) else { return err(format!("offset {off} seconds is not a whole minute within 24 hours")) };
                match secs.checked_add(off).and_then(format_ts) {
                    Some(t) => ok(Value::Str(match name {
                        "std_local_date" => t[..10].to_string(),
                        "std_local_time" => t[11..19].to_string(),
                        _ => format!("{}{o}", &t[..19]),
                    })),
                    None => err(format!("timestamp {secs} is out of range")),
                }
            }
            "std_date_to_unix" => match parse(text(0)?) {
                Some((y, m, d)) => ok(Value::Int(to_days(y, m, d) * 86400)),
                None => err(bad(text(0)?)),
            },
            "std_date_format_timestamp" => match format_ts(int(0)?) {
                Some(t) => ok(Value::Str(t)),
                None => err(format!("timestamp {} is out of range", int(0)?)),
            },
            "std_timestamp_add" => {
                let t = text(0)?;
                let Some(secs) = parse_timestamp(t) else { return err(format!("invalid timestamp `{t}`: expected YYYY-MM-DDTHH:MM:SSZ (UTC)")) };
                match secs.checked_add(int(1)?).and_then(format_ts) {
                    Some(t) => ok(Value::Str(t)),
                    None => err(format!("timestamp out of range: {t} plus {} seconds", int(1)?)),
                }
            }
            "std_timestamp_diff" => match (parse_timestamp(text(0)?), parse_timestamp(text(1)?)) {
                (Some(a), Some(b)) => ok(Value::Int(b - a)),
                (None, _) => err(format!("invalid timestamp `{}`: expected YYYY-MM-DDTHH:MM:SSZ (UTC)", text(0)?)),
                _ => err(format!("invalid timestamp `{}`: expected YYYY-MM-DDTHH:MM:SSZ (UTC)", text(1)?)),
            },
            "std_date_parse_timestamp" => {
                let t = text(0)?;
                match parse_timestamp(t) {
                    Some(secs) => ok(Value::Int(secs)),
                    None => err(format!("invalid timestamp `{t}`: expected YYYY-MM-DDTHH:MM:SSZ (UTC)")),
                }
            }
            _ => Err(Ctl::Fail(ErrorKind::Internal, format!("unknown date function {name}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_and_round_trip() {
        assert_eq!(to_days(1970, 1, 1), 0);
        assert_eq!(from_days(0), (1970, 1, 1));
        assert_eq!(to_days(2000, 3, 1) - to_days(2000, 2, 28), 2); // 2000 is a leap year
        assert_eq!(to_days(1900, 3, 1) - to_days(1900, 2, 28), 1); // 1900 is not
        for z in [-719162, -1, 0, 19000, 2932896] {
            let (y, m, d) = from_days(z);
            assert_eq!(to_days(y, m, d), z);
        }
    }

    #[test]
    fn timestamps() {
        assert_eq!(parse_timestamp("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_timestamp("2024-02-29T23:59:59Z"), Some(1709251199));
        assert_eq!(parse_timestamp("1969-12-31T23:59:59Z"), Some(-1));
        for bad in ["2024-02-29T24:00:00Z", "2024-02-29T23:60:00Z", "2024-02-29 23:00:00Z", "2024-02-29T23:00:00", "2024-02-29T23:00:00+00:00", "2023-02-29T00:00:00Z", "2024-02-29T2a:00:00Z"] {
            assert_eq!(parse_timestamp(bad), None, "{bad}");
        }
    }

    #[test]
    fn iso_weeks() {
        assert_eq!(iso_week(2024, 1, 1), 1);
        assert_eq!(iso_week(2020, 12, 31), 53);
        assert_eq!(iso_week(2021, 1, 3), 53); // still 2020's last week
        assert_eq!(iso_week(2021, 1, 4), 1);
        assert_eq!(iso_week(2024, 12, 30), 1); // belongs to 2025
        assert_eq!(iso_week(2015, 12, 31), 53);
        assert_eq!(iso_week(2016, 1, 1), 53);
        assert_eq!(iso_week(2023, 1, 1), 52);
    }

    #[test]
    fn month_math_helpers() {
        assert!(leap(2024) && !leap(1900) && leap(2000));
        assert_eq!(month_days(2023, 2), 28);
        assert_eq!(month_days(2024, 2), 29);
    }

    #[test]
    fn offsets_and_rfc3339() {
        assert_eq!((parse_offset("+02:00"), parse_offset("-05:30"), parse_offset("Z")), (Some(7200), Some(-19800), Some(0)));
        for bad in ["+24:00", "+2:00", "+02:60", "0200", "+02-00", "z", "+02:0a", ""] {
            assert_eq!(parse_offset(bad), None, "{bad}");
        }
        assert_eq!(format_offset(19800).as_deref(), Some("+05:30"));
        assert_eq!(format_offset(-3600).as_deref(), Some("-01:00"));
        assert_eq!(format_offset(30), None);
        assert_eq!(format_offset(86400), None);
        assert_eq!(parse_rfc3339("2024-02-29T18:29:59-05:30"), Some(1709251199));
        assert_eq!(parse_rfc3339("2024-03-01T01:59:59+02:00"), Some(1709251199));
        for bad in ["2024-02-29T23:59:59.5Z", "2024-02-29T23:59:59", "2024-02-29T23:59:59+0200", "2024-02-29 23:59:59Z"] {
            assert_eq!(parse_rfc3339(bad), None, "{bad}");
        }
    }

    #[test]
    fn timestamp_formats_back() {
        assert_eq!(format_ts(1709251199).as_deref(), Some("2024-02-29T23:59:59Z"));
        assert_eq!(format_ts(-1).as_deref(), Some("1969-12-31T23:59:59Z"));
    }

    #[test]
    fn parse_is_strict() {
        assert!(parse("2024-02-29").is_some());
        assert!(parse("2023-02-29").is_none());
        assert!(parse("2024-2-29").is_none());
        assert!(parse("2024-13-01").is_none());
        assert!(parse("0000-01-01").is_none());
        assert!(parse("+024-01-01").is_none());
        assert!(parse("2024-01-01 ").is_none());
    }
}
