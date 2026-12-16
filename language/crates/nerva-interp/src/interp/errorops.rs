//! Error chains as text (RFC-043 `ErrorOps`): layers joined by `: `.
use super::*;

const SEP: &str = ": ";

fn layers(e: &str) -> Vec<&str> {
    if e.is_empty() { vec![] } else { e.split(SEP).collect() }
}

impl<'a> Interp<'a> {
    pub(super) fn errorops(&self, name: &str, a: &[Value]) -> R {
        let text = |i: usize| if let Some(Value::Str(s)) = a.get(i) { Ok(s.as_str()) } else { Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))) };
        let e = text(0)?;
        Ok(match name {
            "std_error_wrap" => {
                let cause = text(1)?;
                Value::Str(match (e.is_empty(), cause.is_empty()) {
                    (true, _) => cause.to_string(),
                    (_, true) => e.to_string(),
                    _ => format!("{e}{SEP}{cause}"),
                })
            }
            "std_error_chain" => Value::list(layers(e).into_iter().map(|l| Value::Str(l.into())).collect()),
            "std_error_outer" => Value::Str(layers(e).first().copied().unwrap_or("").into()),
            "std_error_root" => Value::Str(layers(e).last().copied().unwrap_or("").into()),
            _ => e.split_once(SEP).map_or(Value::NoneV, |(_, rest)| Value::SomeV(Box::new(Value::Str(rest.into())))),
        })
    }
}
