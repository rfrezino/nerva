//! Process I/O built-ins: argv, stdin, stdout without a newline, stderr. Real streams only when `host`;
//! a test sees what it binds (`FixedArgs`, `FixedStdin`) and `out`/`err` do nothing, as `print` does.
use super::*;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

static ARGS: OnceLock<Vec<String>> = OnceLock::new();

/// Program arguments for `args()` in a real run; set once by the CLI or the built binary.
pub fn set_args(args: Vec<String>) {
    let _ = ARGS.set(args);
}

static RANDOM: AtomicU64 = AtomicU64::new(0);

/// Not cryptographic (`Crypto` is for that): xorshift seeded from the clock, with a counter so two calls in the
/// same instant differ.
fn host_random() -> u64 {
    let n = RANDOM.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut x = t ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..3 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    x
}

impl Interp<'_> {
    /// `random_int(lo, hi)`, both ends included. A test double hands out its values in order, then repeats the
    /// last one, folded into the range (a value already inside it comes back unchanged); empty gives `lo`.
    fn random_int(&self, args: &[Value]) -> R {
        let (Some(Value::Int(lo)), Some(Value::Int(hi))) = (args.first(), args.get(1)) else {
            return Err(Ctl::Fail(ErrorKind::Internal, "random_int needs two integers".into()));
        };
        let width = (*hi as i128) - (*lo as i128) + 1;
        if width < 1 {
            return Err(Ctl::Fail(ErrorKind::Internal, "random_int: empty range".into()));
        }
        let raw: i128 = match (&self.caps.random, self.caps.host) {
            (Some(r), _) => {
                let mut g = r.lock().unwrap_or_else(|e| e.into_inner());
                let v = g.0.get(g.1).or(g.0.last()).copied().unwrap_or(*lo);
                g.1 += 1;
                v as i128
            }
            (None, true) => *lo as i128 + (host_random() as i128 % width),
            _ => return Err(Ctl::Fail(ErrorKind::Capability, "Random is not available".into())),
        };
        Ok(Value::Int((*lo as i128 + (raw - *lo as i128).rem_euclid(width)) as i64))
    }

    pub(super) fn io(&self, name: &str, args: &[Value]) -> R {
        let text = || match args.first() {
            Some(Value::Str(s)) => Ok(s.as_str()),
            _ => Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))),
        };
        Ok(match name {
            "random_int" => self.random_int(args)?,
            "args" => {
                let v = match (&self.caps.args, self.caps.host) {
                    (Some(a), _) => a.clone(),
                    (None, true) => ARGS.get().cloned().unwrap_or_default(),
                    _ => vec![],
                };
                Value::list(v.into_iter().map(Value::Str).collect())
            }
            // only the real machine has an environment; a test sees none
            "env_get" => match (text()?, self.caps.host) {
                (k, _) if self.caps.env.is_some() => self.caps.env.as_ref().and_then(|e| e.get(k)).map_or(Value::NoneV, |v| Value::SomeV(Box::new(Value::Str(v.clone())))),
                (k, true) => std::env::var(k).map_or(Value::NoneV, |v| Value::SomeV(Box::new(Value::Str(v)))),
                _ => Value::NoneV,
            },
            "env_list" => {
                let all = if let Some(e) = &self.caps.env {
                    let mut kv: Vec<_> = e.iter().map(|(k, v)| format!("{k}={v}")).collect();
                    kv.sort();
                    kv.into_iter().map(Value::Str).collect()
                } else if self.caps.host { std::env::vars().map(|(k, v)| Value::Str(format!("{k}={v}"))).collect() } else { vec![] };
                Value::list(all)
            }
            "read_stdin" => match (&self.caps.stdin, self.caps.host) {
                (Some(s), _) => Value::OkV(Box::new(Value::Str(s.clone()))),
                (None, true) => {
                    let mut buf = Vec::new();
                    match std::io::stdin().read_to_end(&mut buf) {
                        Err(e) => Value::ErrV(Box::new(Value::Str(e.to_string()))),
                        Ok(_) => match String::from_utf8(buf) {
                            Ok(s) => Value::OkV(Box::new(Value::Str(s))),
                            Err(_) => Value::ErrV(Box::new(Value::Str("stdin is not valid UTF-8".into()))),
                        },
                    }
                }
                _ => Value::OkV(Box::new(Value::Str(String::new()))),
            },
            "out" | "err" => {
                if self.caps.host {
                    let t = text()?;
                    // a closed pipe (`| head`) is not an error worth reporting
                    if name == "out" {
                        let mut o = std::io::stdout().lock();
                        let _ = o.write_all(t.as_bytes()).and_then(|_| o.flush());
                    } else {
                        let mut o = std::io::stderr().lock();
                        let _ = o.write_all(t.as_bytes()).and_then(|_| o.flush());
                    }
                }
                Value::Unit
            }
            _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("unknown io built-in {name}"))),
        })
    }
}
