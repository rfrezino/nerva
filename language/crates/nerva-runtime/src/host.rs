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
