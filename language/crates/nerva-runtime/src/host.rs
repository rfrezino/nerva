//! Host built-ins a generated program (and the interpreter on the real machine) runs: environment, the temp directory and whole
//! files. The interpreter's test doubles (`FixedEnv`, `MemFs`) stay in `nerva-interp`.
use crate::prelude::*;

/// An OS error as the bare message a utility prints (`No such file or directory`, no `(os error 2)`).
pub fn oserr(e: std::io::Error) -> String {
    let t = e.to_string();
    match t.find(" (os error") {
        Some(i) => t[..i].to_string(),
        None => t,
    }
}

/// `write_file` on the real disk: a crash leaves the old file or the new one, never half of one. The content goes to a
/// synced temp file in the same folder, which then replaces the target (a symlink is followed, permissions are kept).
pub fn write_atomic(path: &str, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0); // tasks may write the same path at once: one temp name each
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let Some(name) = target.file_name() else { return std::fs::write(path, content) };
    let tmp = target.with_file_name(format!(".{}.tmp{}-{}", name.to_string_lossy(), std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let done = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(content)?;
        if let Ok(m) = std::fs::metadata(&target) {
            f.set_permissions(m.permissions())?;
        }
        f.sync_all()?;
        std::fs::rename(&tmp, &target)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}


/// `env_or(name, default)`.
pub fn env_or(a: &[Value]) -> R {
    let (Value::Str(k), Value::Str(d)) = (&a[0], &a[1]) else { return Err(RtError::new(ErrorKind::Internal, "env_or needs text".into())) };
    Ok(Value::Str(std::env::var(k).unwrap_or_else(|_| d.clone())))
}

/// `temp_path(name)`: a path in the temp directory.
pub fn temp_path(a: &[Value]) -> R {
    let Value::Str(name) = &a[0] else { return Err(RtError::new(ErrorKind::Internal, "bad name".into())) };
    Ok(Value::Str(std::env::temp_dir().join(name).to_string_lossy().into()))
}

/// `read_file(path)`.
pub fn read_file(a: &[Value]) -> R {
    let Value::Str(path) = &a[0] else { return Err(RtError::new(ErrorKind::Internal, "bad path".into())) };
    Ok(match std::fs::read_to_string(path) {
        Ok(s) => Value::OkV(Box::new(Value::Str(s))),
        Err(e) => Value::ErrV(Box::new(Value::Str(oserr(e)))),
    })
}

/// `write_file(path, text)`, atomically.
pub fn write_file(a: &[Value]) -> R {
    let (Value::Str(path), Some(Value::Str(c))) = (&a[0], a.get(1)) else { return Err(RtError::new(ErrorKind::Internal, "bad path".into())) };
    Ok(match write_atomic(path, c.as_bytes()) {
        Ok(()) => Value::OkV(Box::new(Value::Unit)),
        Err(e) => Value::ErrV(Box::new(Value::Str(oserr(e)))),
    })
}

/// `env_get(name)`: `Some(value)` or `None`.
pub fn env_get(a: &[Value]) -> R {
    let Value::Str(k) = &a[0] else { return Err(RtError::new(ErrorKind::Internal, "env_get needs text".into())) };
    Ok(std::env::var(k).map_or(Value::NoneV, |v| Value::SomeV(Box::new(Value::Str(v)))))
}

static ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// The program's arguments, set once at start.
pub fn set_args(args: Vec<String>) {
    let _ = ARGS.set(args);
}

/// `args()`.
pub fn args(_: &[Value]) -> R {
    Ok(Value::list(ARGS.get().cloned().unwrap_or_default().into_iter().map(Value::Str).collect()))
}

use crate::config::{ConfigStore, Kind};
use std::collections::BTreeMap;
use std::sync::Mutex;

static STATE: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
static CONFIG: Mutex<Option<ConfigStore>> = Mutex::new(None);

fn text<'a>(v: &'a Value, what: &str) -> Result<&'a str, RtError> {
    match v {
        Value::Str(s) => Ok(s),
        _ => Err(RtError::new(ErrorKind::Internal, format!("{what} needs text"))),
    }
}

/// `state_get(key, default)`.
pub fn state_get(a: &[Value]) -> R {
    let (k, d) = (text(&a[0], "state_get")?, text(&a[1], "state_get")?);
    Ok(Value::Str(STATE.lock().unwrap_or_else(|e| e.into_inner()).get(k).cloned().unwrap_or_else(|| d.to_string())))
}

/// `state_set(key, value)`.
pub fn state_set(a: &[Value]) -> R {
    let (k, v) = (text(&a[0], "state_set")?, text(&a[1], "state_set")?);
    STATE.lock().unwrap_or_else(|e| e.into_inner()).insert(k.to_string(), v.to_string());
    Ok(Value::Unit)
}

/// `state_delete(key)`.
pub fn state_delete(a: &[Value]) -> R {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).remove(text(&a[0], "state_delete")?);
    Ok(Value::Unit)
}

/// `state_keys()`, sorted.
pub fn state_keys(_: &[Value]) -> R {
    Ok(Value::list(STATE.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().map(Value::Str).collect()))
}

/// `config_load(entries, schema)`: `Ok(unit)`, or `Err(problems)`; a program loads its config once.
pub fn config_load(a: &[Value]) -> R {
    let strs = |v: &Value| match v {
        Value::List(l) => l.iter().map(|x| text(x, "config_load").map(str::to_string)).collect::<Result<Vec<_>, _>>(),
        _ => Err(RtError::new(ErrorKind::Internal, "config_load needs lists of text".into())),
    };
    let (entries, schema) = (strs(&a[0])?, strs(&a[1])?);
    let mut cell = CONFIG.lock().unwrap_or_else(|e| e.into_inner());
    if cell.is_some() {
        return Err(RtError::new(ErrorKind::Config, "config already loaded".into()));
    }
    Ok(match ConfigStore::load(&entries, &schema) {
        Ok(s) => {
            *cell = Some(s);
            Value::OkV(Box::new(Value::Unit))
        }
        Err(problems) => Value::ErrV(Box::new(Value::Str(problems))),
    })
}

fn config_get(name: &str, a: &[Value], kind: Kind) -> R {
    let key = text(&a[0], name)?;
    let cell = CONFIG.lock().unwrap_or_else(|e| e.into_inner());
    let store = cell.as_ref().ok_or_else(|| RtError::new(ErrorKind::Config, format!("config key `{key}` read before the config was loaded")))?;
    let v = store.get(key, kind).map_err(|m| RtError::new(ErrorKind::Config, m))?;
    Ok(match kind {
        Kind::Text => Value::Str(v.into()),
        Kind::Integer => Value::Int(v.parse().unwrap_or(0)),
        Kind::Bool => Value::Bool(v == "true"),
        Kind::Secret => Value::Secret(Secret::new(v)),
    })
}

pub fn config_text(a: &[Value]) -> R {
    config_get("config_text", a, Kind::Text)
}
pub fn config_integer(a: &[Value]) -> R {
    config_get("config_integer", a, Kind::Integer)
}
pub fn config_bool(a: &[Value]) -> R {
    config_get("config_bool", a, Kind::Bool)
}
pub fn config_secret(a: &[Value]) -> R {
    config_get("config_secret", a, Kind::Secret)
}

/// `reveal(secret)`.
pub fn reveal(a: &[Value]) -> R {
    match &a[0] {
        Value::Secret(s) => Ok(Value::Str(s.reveal().to_string())),
        _ => Err(RtError::new(ErrorKind::Internal, "reveal needs a Secret".into())),
    }
}

/// `now()`: seconds since the Unix epoch.
pub fn now(_: &[Value]) -> R {
    Ok(Value::Int(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)))
}

/// `monotonic_ms()`: milliseconds on a clock that never goes back; the origin is the first call.
pub fn monotonic_ms(_: &[Value]) -> R {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    Ok(Value::Int(START.get_or_init(std::time::Instant::now).elapsed().as_millis() as i64))
}

/// `pause(ms)`.
pub fn pause(a: &[Value]) -> R {
    if let Value::Int(ms) = &a[0] {
        std::thread::sleep(std::time::Duration::from_millis((*ms).max(0) as u64));
    }
    Ok(Value::Unit)
}

/// The real-disk filesystem built-ins (`append_file`, `list_dir`, ...): `Ok(value)` or the OS error text.
pub fn fs_real(name: &str, p: &str, q: &str) -> Result<Value, String> {
    use std::fs;
    let io = |r: std::io::Result<()>| r.map(|_| Value::Unit).map_err(oserr);
    match name {
        "append_file" => {
            use std::io::Write;
            io(fs::OpenOptions::new().append(true).create(true).open(p).and_then(|mut f| f.write_all(q.as_bytes())))
        }
        "remove_file" => io(fs::remove_file(p)),
        "remove_dir" => io(fs::remove_dir(p)),
        "create_dir" => io(fs::create_dir(p)),
        "create_dir_all" => io(fs::create_dir_all(p)),
        "rename" => io(fs::rename(p, q)),
        "copy_file" => io(fs::copy(p, q).map(|_| ())),
        "list_dir" => fs::read_dir(p).map_err(oserr).and_then(|rd| {
            let mut v = rd.map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned())).collect::<Result<Vec<_>, _>>().map_err(oserr)?;
            v.sort();
            Ok(Value::list(v.into_iter().map(Value::Str).collect()))
        }),
        "path_kind" => Ok(Value::Str(match fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_symlink() => "symlink",
            Ok(m) if m.is_dir() => "dir",
            Ok(_) => "file",
            Err(_) => "none",
        }.into())),
        "file_size" => fs::metadata(p).map(|m| Value::Int(m.len() as i64)).map_err(oserr),
        "read_link" => fs::read_link(p).map(|t| Value::Str(t.to_string_lossy().into_owned())).map_err(oserr),
        "canonicalize" => fs::canonicalize(p).map(|t| Value::Str(t.to_string_lossy().into_owned())).map_err(oserr),
        "current_dir" => std::env::current_dir().map(|t| Value::Str(t.to_string_lossy().into_owned())).map_err(oserr),
        "make_link" => io(fs::hard_link(p, q)),
        "touch" => io(match fs::File::open(p) {
            Ok(f) => f.set_modified(std::time::SystemTime::now()),
            Err(_) => fs::File::create(p).map(|_| ()),
        }),
        _ => Err(format!("unknown fs built-in {name}")),
    }
}

/// The same, wrapped as the program sees it: `path_kind` is the text, the others a `Result`.
pub fn fs(name: &str, a: &[Value]) -> R {
    let t = |i: usize| match a.get(i) {
        Some(Value::Str(s)) => Ok(s.as_str()),
        _ => Err(RtError::new(ErrorKind::Internal, format!("{name} needs text"))),
    };
    let (p, q) = (if a.is_empty() { "" } else { t(0)? }, if a.len() > 1 { t(1)? } else { "" });
    Ok(match (fs_real(name, p, q), name) {
        (Ok(v), "path_kind") => v,
        (Ok(v), _) => Value::OkV(Box::new(v)),
        (Err(e), _) => Value::ErrV(Box::new(Value::Str(e))),
    })
}

/// `read_bytes`, `write_bytes` and `append_bytes` on the real disk.
pub fn bytes_io(name: &str, a: &[Value]) -> R {
    let (Some(Value::Str(path)), data) = (a.first(), a.get(1)) else { return Err(RtError::new(ErrorKind::Internal, format!("{name} needs a path"))) };
    let data: Option<&[u8]> = match data {
        Some(Value::Bytes(b)) => Some(b.as_slice()),
        None => None,
        _ => return Err(RtError::new(ErrorKind::Internal, format!("{name} needs bytes"))),
    };
    let r: Result<Value, String> = match name {
        "read_bytes" => std::fs::read(path).map(|b| Value::Bytes(Arc::new(b))).map_err(oserr),
        "write_bytes" => write_atomic(path, data.unwrap_or_default()).map(|_| Value::Unit).map_err(oserr),
        _ => {
            use std::io::Write;
            std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut f| f.write_all(data.unwrap_or_default())).map(|_| Value::Unit).map_err(oserr)
        }
    };
    Ok(match r {
        Ok(v) => Value::OkV(Box::new(v)),
        Err(e) => Value::ErrV(Box::new(Value::Str(e))),
    })
}

static RANDOM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Not cryptographic (`Crypto` is for that): xorshift seeded from the clock, with a counter so two calls in the same instant differ.
pub fn host_random() -> u64 {
    let n = RANDOM.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut x = t ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..3 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    x
}

/// `random_int(lo, hi)`, both ends included, on the real machine.
pub fn random_int(a: &[Value]) -> R {
    let (Some(Value::Int(lo)), Some(Value::Int(hi))) = (a.first(), a.get(1)) else {
        return Err(RtError::new(ErrorKind::Internal, "random_int needs two integers".into()));
    };
    let width = (*hi as i128) - (*lo as i128) + 1;
    if width < 1 {
        return Err(RtError::new(ErrorKind::Internal, "random_int: empty range".into()));
    }
    Ok(Value::Int((*lo as i128 + (host_random() as i128 % width)) as i64))
}

/// `env_list()`: every `KEY=value`.
pub fn env_list(_: &[Value]) -> R {
    Ok(Value::list(std::env::vars().map(|(k, v)| Value::Str(format!("{k}={v}"))).collect()))
}

/// `read_stdin()`: all of standard input as text.
pub fn read_stdin(_: &[Value]) -> R {
    use std::io::Read;
    let mut buf = Vec::new();
    Ok(match std::io::stdin().read_to_end(&mut buf) {
        Err(e) => Value::ErrV(Box::new(Value::Str(e.to_string()))),
        Ok(_) => match String::from_utf8(buf) {
            Ok(s) => Value::OkV(Box::new(Value::Str(s))),
            Err(_) => Value::ErrV(Box::new(Value::Str("stdin is not valid UTF-8".into()))),
        },
    })
}

fn stream(name: &str, a: &[Value]) -> R {
    use std::io::Write;
    let t = text(&a[0], name)?;
    // a closed pipe (`| head`) is not an error worth reporting
    if name == "out" {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(t.as_bytes()).and_then(|_| o.flush());
    } else {
        let mut o = std::io::stderr().lock();
        let _ = o.write_all(t.as_bytes()).and_then(|_| o.flush());
    }
    Ok(Value::Unit)
}

pub fn out(a: &[Value]) -> R {
    stream("out", a)
}
pub fn err(a: &[Value]) -> R {
    stream("err", a)
}

/// `std_log_write(level, message)`: one line on standard error.
pub fn std_log_write(a: &[Value]) -> R {
    let (Value::Str(level), Value::Str(msg)) = (&a[0], &a[1]) else { return Err(RtError::new(ErrorKind::Internal, "log needs a level and a message".into())) };
    eprintln!("{level} {msg}");
    Ok(Value::Unit)
}

/// `std_log_lines()`: the real machine keeps no lines, so it is empty.
pub fn std_log_lines(_: &[Value]) -> R {
    Ok(Value::list(vec![]))
}

// ---- processes ----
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


/// `std_process_run(prog, args)` and `std_process_run_within(prog, args, seconds)`: a program started directly, no shell.
pub fn process(name: &str, a: &[Value]) -> R {
    let bad = || RtError::new(ErrorKind::Internal, format!("{name}: needs a program, a list of text arguments and, for run_within, seconds"));
    let (Some(Value::Str(prog)), Some(Value::List(xs))) = (a.first(), a.get(1)) else { return Err(bad()) };
    let argv = xs.iter().map(|v| if let Value::Str(s) = v { Ok(s.clone()) } else { Err(bad()) }).collect::<Result<Vec<_>, _>>()?;
    let limit = match (name, a.get(2)) {
        ("std_process_run_within", Some(Value::Int(n))) if *n >= 1 => Some(Duration::from_secs(*n as u64)),
        ("std_process_run_within", _) => return Ok(Value::ErrV(Box::new(Value::Str("seconds must be at least 1".into())))),
        _ => None,
    };
    Ok(match exec(prog, &argv, limit) {
        Ok(s) => Value::OkV(Box::new(Value::Str(s))),
        Err(e) => Value::ErrV(Box::new(Value::Str(e))),
    })
}

pub fn std_process_run(a: &[Value]) -> R {
    process("std_process_run", a)
}
pub fn std_process_run_within(a: &[Value]) -> R {
    process("std_process_run_within", a)
}

// ---- HTTP client ----
#[cfg(feature = "webclient")]
fn send(method: &str, url: &str, content_type: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
    let req = agent.request(method, url);
    let res = if method == "POST" { req.set("Content-Type", content_type).send_bytes(body) } else { req.call() };
    match res {
        Ok(r) => {
            let mut out = Vec::new();
            // Capped at 4 MiB so a hostile server cannot fill memory.
            r.into_reader().take(4 << 20).read_to_end(&mut out).map_err(|e| format!("{url}: {e}"))?;
            Ok(out)
        }
        Err(ureq::Error::Status(code, r)) => {
            let mut out = Vec::new();
            let _ = r.into_reader().take(4096).read_to_end(&mut out);
            Err(format!("{code}: {}", String::from_utf8_lossy(&out)))
        }
        Err(e) => Err(format!("{url}: {e}")),
    }
}

/// `std_http_get`, `std_http_post` and their `_bytes` forms: one request on the real network.
#[cfg(feature = "webclient")]
pub fn webclient(name: &str, a: &[Value]) -> R {
    let bad = || RtError::new(ErrorKind::Internal, format!("{name}: needs a url, and for post a content type and a body"));
    let as_bytes = name.ends_with("_bytes");
    let text = |i: usize| match a.get(i) {
        Some(Value::Str(s)) => Ok(s.as_str()),
        _ => Err(bad()),
    };
    let url = text(0)?;
    let body = |i: usize| match a.get(i) {
        Some(Value::Str(s)) if !as_bytes => Ok(s.as_bytes().to_vec()),
        Some(Value::Bytes(b)) if as_bytes => Ok(b.to_vec()),
        _ => Err(bad()),
    };
    let res = if name.starts_with("std_http_post") { send("POST", url, text(1)?, &body(2)?) } else { send("GET", url, "", &[]) };
    Ok(match res.and_then(|b| if as_bytes { Ok(Value::Bytes(Arc::new(b))) } else { String::from_utf8(b).map(Value::Str).map_err(|_| format!("{url}: stream did not contain valid UTF-8")) }) {
        Ok(v) => Value::OkV(Box::new(v)),
        Err(e) => Value::ErrV(Box::new(Value::Str(e))),
    })
}

/// `s3_presign(method, key, expires)`: a presigned URL for the bucket named in `S3_*` in the environment.
pub fn s3_presign(a: &[Value]) -> R {
    let (Value::Str(method), Value::Str(key), Value::Int(expires)) = (&a[0], &a[1], &a[2]) else { return Err(RtError::new(ErrorKind::Internal, "s3_presign needs a method, a key and a lifetime".into())) };
    let env = |k: &str| std::env::var(k).map_err(|_| RtError::new(ErrorKind::Config, format!("{k} is not set")));
    let (endpoint, bucket) = (env("S3_ENDPOINT")?, env("S3_BUCKET")?);
    let (scheme, host) = endpoint.split_once("://").ok_or_else(|| RtError::new(ErrorKind::Config, "S3_ENDPOINT must look like https://host".into()))?;
    let region = std::env::var("S3_REGION").unwrap_or_else(|_| "auto".into());
    let (access, secret) = (env("S3_ACCESS_KEY")?, env("S3_SECRET_KEY")?);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let creds = crate::s3::Creds { access: &access, secret: &secret, region: &region };
    let path = format!("/{bucket}/{key}");
    Ok(Value::Str(crate::s3::presign(method, scheme, host.trim_end_matches('/'), &path, &creds, (*expires).clamp(1, 604800) as u64, &crate::s3::amz_date(now))))
}

/// `row_fields(row, n)`: the `n` fields of a C `char**` row (a MYSQL_ROW), NULL as none.
pub fn row_fields(a: &[Value]) -> R {
    let (Value::Int(row), Value::Int(n)) = (&a[0], &a[1]) else { return Err(RtError::new(ErrorKind::Internal, "row_fields needs two integers".into())) };
    // shortcut: trusts the caller that `row` is a C `char**` with `n` entries (e.g. a MYSQL_ROW); a wrong address crashes the process
    let fields = (0..*n as usize).map(|i| unsafe {
        let p = if *row == 0 { std::ptr::null() } else { *(*row as *const *const std::os::raw::c_char).add(i) };
        if p.is_null() { Value::NoneV } else { Value::SomeV(Box::new(Value::Str(std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()))) }
    });
    Ok(Value::list(fields.collect()))
}
