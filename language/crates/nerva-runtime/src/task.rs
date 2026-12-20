//! Tasks and locks (RFC-014 native path): `spawn` runs on its own thread, a `scope` joins every task started in it.
use crate::prelude::*;
use std::cell::RefCell;
use std::sync::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

thread_local! {
    static SCOPES: RefCell<Vec<Vec<TaskRef>>> = const { RefCell::new(Vec::new()) };
}

/// Starts `f` on its own thread; the task belongs to the innermost open `scope` of the calling thread.
pub fn spawn(f: impl FnOnce() -> R + Send + 'static) -> R {
    let task = TaskRef(Arc::new(Mutex::new(Some(std::thread::spawn(f)))));
    SCOPES.with(|s| match s.borrow_mut().last_mut() {
        Some(top) => {
            top.push(task.clone());
            Ok(Value::Task(task))
        }
        None => Err(RtError::new(ErrorKind::Internal, "`spawn` outside a `scope`".into())),
    })
}

/// `join(task)`: its result; a task joins once.
pub fn join(t: &TaskRef) -> R {
    let handle = t.0.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or_else(|| RtError::new(ErrorKind::Task, "task was already joined".into()))?;
    handle.join().unwrap_or_else(|_| Err(RtError::new(ErrorKind::Task, "task panicked".into())))
}

/// For tasks nobody joined: an error they returned or a failure is reported, a task already joined is fine.
pub fn join_if_running(t: &TaskRef) -> Result<(), RtError> {
    let taken = t.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    match taken {
        None => Ok(()),
        Some(h) => match h.join().unwrap_or_else(|_| Err(RtError::new(ErrorKind::Task, "task panicked".into()))) {
            Ok(Value::ErrV(e)) => Err(RtError::new(ErrorKind::Task, format!("task returned an error: {e:?}"))),
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        },
    }
}

/// An open `scope`: dropping it (an early `return` or `?`) still waits for its tasks; `finish` also reports a failed one.
pub struct Scope(bool);

impl Scope {
    pub fn open() -> Scope {
        SCOPES.with(|s| s.borrow_mut().push(vec![]));
        Scope(true)
    }

    fn join_all(&mut self) -> Option<String> {
        if !std::mem::replace(&mut self.0, false) {
            return None;
        }
        let tasks = SCOPES.with(|s| s.borrow_mut().pop()).unwrap_or_default();
        let mut failure = None;
        for t in tasks {
            if let Err(e) = join_if_running(&t) {
                failure.get_or_insert(e.message);
            }
        }
        failure
    }

    pub fn finish(mut self, body: Value) -> R {
        match self.join_all() {
            Some(m) => Err(RtError::new(ErrorKind::Task, format!("a task failed: {m}"))),
            None => Ok(body),
        }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        self.join_all();
    }
}

/// A held lock, released when dropped.
#[allow(dead_code)]
pub enum Guard<'a> {
    Exclusive(std::sync::MutexGuard<'a, ()>),
    Read(RwLockReadGuard<'a, ()>),
    Write(RwLockWriteGuard<'a, ()>),
}

/// `with` modes: 0 exclusive (a Mutex), 1 read, 2 write (a RwLock).
pub fn hold(lock: &Value, mode: u8) -> Result<Guard<'_>, RtError> {
    match (lock, mode) {
        (Value::Lock(l), 0) => Ok(Guard::Exclusive(l.0.lock().unwrap_or_else(|e| e.into_inner()))),
        (Value::RwLock(l), 1) => Ok(Guard::Read(l.0.read().unwrap_or_else(|e| e.into_inner()))),
        (Value::RwLock(l), 2) => Ok(Guard::Write(l.0.write().unwrap_or_else(|e| e.into_inner()))),
        _ => Err(RtError::new(ErrorKind::Internal, "`with` needs a Mutex, or a RwLock with `read` or `write`".into())),
    }
}

pub fn mutex() -> Value {
    Value::Lock(LockRef(Arc::new(Mutex::new(()))))
}

pub fn rwlock() -> Value {
    Value::RwLock(RwLockRef(Arc::new(RwLock::new(()))))
}
