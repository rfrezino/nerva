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
