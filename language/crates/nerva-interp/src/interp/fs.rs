//! Filesystem built-ins. With `MemFs` bound everything lives in the in-memory store (files are keys, an
//! explicit directory is a key with a trailing `/`, directories also exist implicitly above any file);
//! on the real machine they use the disk; otherwise Filesystem is not available.
use super::*;
use std::collections::{BTreeSet, HashMap};

type Store = HashMap<String, Vec<u8>>;
type Out = Result<Value, String>;

const NOENT: &str = "No such file or directory";

/// An OS error as the bare message a utility prints (`No such file or directory`, no `(os error 2)`).
pub(super) fn oserr(e: std::io::Error) -> String {
    let t = e.to_string();
    match t.find(" (os error") {
        Some(i) => t[..i].to_string(),
        None => t,
    }
}

/// `write_file` on the real disk: a crash leaves the old file or the new one, never half of one. The content goes to a
/// synced temp file in the same folder, which then replaces the target (a symlink is followed, permissions are kept).
pub(super) fn write_atomic(path: &str, content: &[u8]) -> std::io::Result<()> {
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

fn norm(p: &str) -> &str {
    if p.len() > 1 { p.trim_end_matches('/') } else { p }
}
fn unit() -> Out {
    Ok(Value::Unit)
}
fn text(s: impl Into<String>) -> Out {
    Ok(Value::Str(s.into()))
}

fn mem_is_dir(m: &Store, p: &str) -> bool {
    let pre = format!("{p}/");
    p == "/mem" || p == "/" || m.keys().any(|k| k.starts_with(&pre))
}
fn mem_kind(m: &Store, p: &str) -> &'static str {
    if m.contains_key(p) { "file" } else if mem_is_dir(m, p) { "dir" } else { "none" }
}
fn parent(p: &str) -> &str {
    match p.rfind('/') {
        Some(0) | None => "/",
        Some(i) => &p[..i],
    }
}

fn mem(m: &mut Store, name: &str, p: &str, q: &str) -> Out {
    let (p, qn) = (norm(p), norm(q));
    let kind = mem_kind(m, p);
    match name {
        "append_file" => {
            if kind == "dir" {
                return Err("Is a directory".into());
            }
            if mem_kind(m, parent(p)) != "dir" {
                return Err(NOENT.into());
            }
            m.entry(p.to_string()).or_default().extend_from_slice(q.as_bytes());
            unit()
        }
        "remove_file" => match kind {
            "file" => {
                m.remove(p);
                unit()
            }
            "dir" => Err("Is a directory".into()),
            _ => Err(NOENT.into()),
        },
        "remove_dir" => match kind {
            "none" => Err(NOENT.into()),
            "file" => Err("Not a directory".into()),
            _ if m.keys().any(|k| k.starts_with(&format!("{p}/")) && *k != format!("{p}/")) => Err("Directory not empty".into()),
            _ => {
                m.remove(&format!("{p}/"));
                unit()
            }
        },
        "create_dir" => {
            if kind != "none" {
                return Err("File exists".into());
            }
            if mem_kind(m, parent(p)) != "dir" {
                return Err(NOENT.into());
            }
            m.insert(format!("{p}/"), Vec::new());
            unit()
        }
        "create_dir_all" => {
            if kind == "file" {
                return Err("File exists".into());
            }
            let mut cur = String::new();
            for part in p.split('/').filter(|s| !s.is_empty()) {
                cur = format!("{cur}/{part}");
                if cur != "/mem" && !m.contains_key(&cur) {
                    m.insert(format!("{cur}/"), Vec::new());
                }
            }
            unit()
        }
        "rename" => {
            if kind == "none" {
                return Err(NOENT.into());
            }
            if kind == "file" {
                let c = m.remove(p).unwrap_or_default();
                m.remove(&format!("{qn}/"));
                m.insert(qn.to_string(), c);
            } else {
                let pre = format!("{p}/");
                let moved: Vec<String> = m.keys().filter(|k| k.starts_with(&pre)).cloned().collect();
                for k in moved {
                    let c = m.remove(&k).unwrap_or_default();
                    m.insert(format!("{qn}/{}", &k[pre.len()..]), c);
                }
                m.entry(format!("{qn}/")).or_default();
            }
            unit()
        }
        "copy_file" => match m.get(p).cloned() {
            Some(c) => {
                m.insert(qn.to_string(), c);
                unit()
            }
            None if kind == "dir" => Err("Is a directory".into()),
            None => Err(NOENT.into()),
        },
        "list_dir" => match kind {
            "none" => Err(NOENT.into()),
            "file" => Err("Not a directory".into()),
            _ => {
                let pre = format!("{p}/");
                let names: BTreeSet<&str> = m.keys().filter_map(|k| k.strip_prefix(&pre)).filter_map(|r| r.split('/').next()).filter(|n| !n.is_empty()).collect();
                Ok(Value::list(names.into_iter().map(|n| Value::Str(n.into())).collect()))
            }
        },
        "path_kind" => text(kind),
        "file_size" => match m.get(p) {
            Some(c) => Ok(Value::Int(c.len() as i64)),
            None if kind == "dir" => Ok(Value::Int(0)),
            None => Err(NOENT.into()),
        },
        "read_link" => Err(if kind == "none" { NOENT } else { "Invalid argument" }.into()),
        "canonicalize" => if kind == "none" { Err(NOENT.into()) } else { text(p) },
        "current_dir" => text("/mem"),
        "make_link" => Err("not supported in memory".into()),
        "touch" => {
            if kind == "none" {
                m.insert(p.to_string(), Vec::new());
            }
            unit()
        }
        _ => Err(format!("unknown fs built-in {name}")),
    }
}

fn real(name: &str, p: &str, q: &str) -> Out {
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
        "path_kind" => text(match fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_symlink() => "symlink",
            Ok(m) if m.is_dir() => "dir",
            Ok(_) => "file",
            Err(_) => "none",
        }),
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

impl Interp<'_> {
    pub(super) fn fs(&self, name: &str, a: &[Value]) -> R {
        let t = |i: usize| match a.get(i) {
            Some(Value::Str(s)) => Ok(s.as_str()),
            _ => Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))),
        };
        let (p, q) = (if a.is_empty() { "" } else { t(0)? }, if a.len() > 1 { t(1)? } else { "" });
        let r = match (&self.caps.fs, self.caps.host) {
            (Some(m), _) => mem(&mut m.lock().unwrap_or_else(|e| e.into_inner()), name, p, q),
            (None, true) => real(name, p, q),
            _ => return Err(Ctl::Fail(ErrorKind::Capability, "Filesystem is not available".into())),
        };
        Ok(match (r, name) {
            (Ok(v), "path_kind") => v,
            (Ok(v), _) => Value::OkV(Box::new(v)),
            (Err(e), _) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }
}

impl Interp<'_> {
    /// `read_bytes`, `write_bytes` and `append_bytes` (RFC-058): the same store and the same errors as the text ones.
    pub(super) fn bytes_io(&self, name: &str, a: &[Value]) -> R {
        let (Some(Value::Str(path)), data) = (a.first(), a.get(1)) else { return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs a path"))) };
        let data: Option<&[u8]> = match data {
            Some(Value::Bytes(b)) => Some(b.as_slice()),
            None => None,
            _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs bytes"))),
        };
        let r: Out = match (&self.caps.fs, self.caps.host, name) {
            (Some(m), _, _) => {
                let mut m = m.lock().unwrap_or_else(|e| e.into_inner());
                let p = norm(path);
                match (name, data) {
                    ("read_bytes", _) => match m.get(p) {
                        Some(c) => Ok(Value::Bytes(Arc::new(c.clone()))),
                        None if mem_kind(&m, p) == "dir" => Err("Is a directory".into()),
                        None => Err(NOENT.into()),
                    },
                    ("write_bytes", Some(d)) => {
                        m.insert(p.to_string(), d.to_vec());
                        unit()
                    }
                    (_, Some(d)) if mem_kind(&m, p) == "dir" => {
                        let _ = d;
                        Err("Is a directory".into())
                    }
                    (_, Some(_)) if mem_kind(&m, parent(p)) != "dir" => Err(NOENT.into()),
                    (_, Some(d)) => {
                        m.entry(p.to_string()).or_default().extend_from_slice(d);
                        unit()
                    }
                    _ => Err(format!("{name} needs bytes")),
                }
            }
            (None, true, "read_bytes") => std::fs::read(path).map(|b| Value::Bytes(Arc::new(b))).map_err(oserr),
            (None, true, "write_bytes") => write_atomic(path, data.unwrap_or_default()).map(|_| Value::Unit).map_err(oserr),
            (None, true, _) => {
                use std::io::Write;
                std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut f| f.write_all(data.unwrap_or_default())).map(|_| Value::Unit).map_err(oserr)
            }
            _ => return Err(Ctl::Fail(ErrorKind::Capability, "Filesystem is not available".into())),
        };
        Ok(match r {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }
}

/// `read_lines(path, offset, count)`: up to `count` lines from byte `offset`, each with its terminator, so the next offset is
/// `offset` plus the byte length of what was returned. Strict UTF-8; an offset at or past the end gives an empty list.
pub(super) fn lines_from(mut src: impl std::io::BufRead + std::io::Seek, offset: i64, count: i64) -> Result<Value, String> {
    if offset < 0 || count < 1 {
        return Err("offset must be 0 or more and count at least 1".into());
    }
    src.seek(std::io::SeekFrom::Start(offset as u64)).map_err(oserr)?;
    let mut out = Vec::new();
    for _ in 0..count {
        let mut buf = Vec::new();
        if src.read_until(b'\n', &mut buf).map_err(oserr)? == 0 {
            break;
        }
        out.push(Value::Str(String::from_utf8(buf).map_err(|_| "the lines are not valid UTF-8 at that offset".to_string())?));
    }
    Ok(Value::list(out))
}
