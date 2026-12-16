//! `ProcessOps` host primitives (RFC-043): a program started directly, no shell, no standard input.
use super::*;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn drain<T: Read + Send + 'static>(p: Option<T>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(mut p) = p {
            let _ = p.read_to_end(&mut b);
        }
        b
    })
}

/// Runs `prog`; a `limit` kills it when it runs longer. Shortcut: polls every 10 ms, and a grandchild that keeps the pipes open delays the return.
fn exec(prog: &str, argv: &[String], limit: Option<Duration>) -> Result<String, String> {
    let mut child = Command::new(prog).args(argv).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{prog}: {e}"))?;
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let started = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| format!("{prog}: {e}"))? {
            Some(s) => break s,
            None if limit.is_some_and(|l| started.elapsed() >= l) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{prog}: timed out after {} seconds", limit.map_or(0, |l| l.as_secs())));
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if status.success() {
        return Ok(String::from_utf8_lossy(&out).into_owned());
    }
    let err = String::from_utf8_lossy(&err).trim().to_string();
    Err(if err.is_empty() { format!("{prog}: {status}") } else { err })
}

impl<'a> Interp<'a> {
    pub(super) fn process(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name}: needs a program, a list of text arguments and, for run_within, seconds"));
        let (Some(Value::Str(prog)), Some(Value::List(xs))) = (a.first(), a.get(1)) else { return Err(bad()) };
        let argv = xs.iter().map(|v| if let Value::Str(s) = v { Ok(s.clone()) } else { Err(bad()) }).collect::<Result<Vec<_>, _>>()?;
        let limit = match (name, a.get(2)) {
            ("std_process_run_within", Some(Value::Int(n))) if *n >= 1 => Some(Duration::from_secs(*n as u64)),
            ("std_process_run_within", _) => return Ok(Value::ErrV(Box::new(Value::Str("seconds must be at least 1".into())))),
            _ => None,
        };
        let res = match (&self.caps.process, self.caps.host) {
            (Some(m), _) => {
                let line = std::iter::once(prog.as_str()).chain(argv.iter().map(String::as_str)).collect::<Vec<_>>().join(" ");
                m.get(&line).or_else(|| m.get(prog)).cloned().ok_or_else(|| format!("{prog}: no such program"))
            }
            (None, true) => exec(prog, &argv, limit),
            _ => return Err(Ctl::Fail(ErrorKind::Capability, "Process is not available".into())),
        };
        Ok(match res {
            Ok(s) => Value::OkV(Box::new(Value::Str(s))),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }
}
