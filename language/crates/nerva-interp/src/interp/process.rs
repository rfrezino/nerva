//! `ProcessOps` host primitives (RFC-043): a program started directly, no shell, no standard input.
use super::*;

impl<'a> Interp<'a> {
    pub(super) fn process(&self, name: &str, a: &[Value]) -> R {
        let (Some(Value::Str(prog)), Some(Value::List(xs))) = (a.first(), a.get(1)) else { return nerva_runtime::host::process(name, a).map_err(Ctl::from) };
        match (&self.caps.process, self.caps.host) {
            (Some(m), _) => {
                let argv: Vec<&str> = xs.iter().filter_map(|v| if let Value::Str(s) = v { Some(s.as_str()) } else { None }).collect();
                let line = std::iter::once(prog.as_str()).chain(argv).collect::<Vec<_>>().join(" ");
                Ok(match m.get(&line).or_else(|| m.get(prog)).cloned().ok_or_else(|| format!("{prog}: no such program")) {
                    Ok(s) => Value::OkV(Box::new(Value::Str(s))),
                    Err(e) => Value::ErrV(Box::new(Value::Str(e))),
                })
            }
            (None, true) => nerva_runtime::host::process(name, a).map_err(Ctl::from),
            _ => Err(Ctl::Fail(ErrorKind::Capability, "Process is not available".into())),
        }
    }
}
