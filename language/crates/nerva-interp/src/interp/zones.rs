//! Named time zones (RFC-043) from the IANA database bundled in `chrono-tz`.
use super::*;
use chrono::{LocalResult, NaiveDateTime, Offset, TimeZone};

fn zone(name: &str) -> Result<chrono_tz::Tz, String> {
    name.parse::<chrono_tz::Tz>().map_err(|_| format!("unknown time zone `{name}`"))
}

impl<'a> Interp<'a> {
    pub(super) fn zones(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name}: wrong arguments"));
        let res = |r: Result<Value, String>| Ok(match r {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        });
        match (name, a) {
            ("std_zone_valid", [Value::Str(z)]) => Ok(Value::Bool(zone(z).is_ok())),
            ("std_zone_offset", [Value::Str(z), Value::Int(secs)]) => res(zone(z).and_then(|tz| {
                let utc = chrono::DateTime::from_timestamp(*secs, 0).ok_or("time out of range")?;
                Ok(Value::Int(i64::from(tz.offset_from_utc_datetime(&utc.naive_utc()).fix().local_minus_utc())))
            })),
            ("std_zone_to_unix", [Value::Str(z), Value::Str(local)]) => res(zone(z).and_then(|tz| {
                if local.len() != 19 {
                    return Err("a local time is YYYY-MM-DDTHH:MM:SS".to_string());
                }
                let naive = NaiveDateTime::parse_from_str(local, "%Y-%m-%dT%H:%M:%S").map_err(|_| "a local time is YYYY-MM-DDTHH:MM:SS".to_string())?;
                match tz.from_local_datetime(&naive) {
                    LocalResult::Single(t) => Ok(Value::Int(t.timestamp())),
                    LocalResult::Ambiguous(first, _) => Ok(Value::Int(first.timestamp())),
                    LocalResult::None => Err(format!("{local} does not exist in {z} (clocks skip it)")),
                }
            })),
            _ => Err(bad()),
        }
    }
}
