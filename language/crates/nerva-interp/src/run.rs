use crate::interp::{items, Interp};
use crate::value::*;
use nerva_parser::*;
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize, Debug)]
pub struct TestOutcome {
    pub name: String,
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Runs tests in declaration order; `only` limits them by name.
pub fn run_tests(p: &Program, only: Option<&[String]>) -> Vec<TestOutcome> {
    let arc = Arc::new(p.clone());
    items(p)
        .filter_map(|i| if let Item::Test(t) = i { Some(t) } else { None })
        .filter(|t| only.is_none_or(|o| o.contains(&t.name)))
        .map(|t| {
            let mut it = Interp::new(&arc, false);
            it.prog = Some(arc.clone());
            let r = it.block(&t.body);
            match r {
                Ok(_) => TestOutcome { name: t.name.clone(), status: "pass", message: None },
                Err(Ctl::Fail(m)) => TestOutcome { name: t.name.clone(), status: "fail", message: Some(m) },
                Err(Ctl::Ret(_)) => TestOutcome { name: t.name.clone(), status: "fail", message: Some("unexpected early return".into()) },
            }
        })
        .collect()
}

/// Runs `fn main()` against the real machine.
pub fn run_main(p: &Program) -> Result<(), String> {
    let arc = Arc::new(p.clone());
    let mut it = Interp::new(&arc, true);
    it.prog = Some(arc.clone());
    let app = items(p).find_map(|i| if let Item::Application(a) = i { Some(a) } else { None });
    // without an application, the entry is the class function named `main` (e.g. `Hello.main`)
    let default = it.fns.keys().find(|k| **k == "main" || k.ends_with(".main")).copied().unwrap_or("main");
    let entry = match app {
        Some(a) => {
            for b in &a.binds {
                it.bindings.insert(b.contract.clone(), b.implementation.clone());
            }
            a.start.as_ref().map_or(default, |s| s.name.as_str())
        }
        None => default,
    };
    match it.call(entry, vec![]) {
        Ok(Value::ErrV(e)) => Err(format!("main returned an error: {e:?}")),
        Ok(_) => Ok(()),
        Err(Ctl::Fail(m)) => Err(m),
        Err(Ctl::Ret(_)) => Err("unexpected early return".into()),
    }
}

/// `join`: waits for the task and yields what its function returned.
pub(crate) fn join_task(t: &TaskRef) -> R {
    let handle = t.0.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or_else(|| Ctl::Fail("task was already joined".into()))?;
    handle.join().unwrap_or_else(|_| Err(Ctl::Fail("task panicked".into())))
}

/// Used by `scope` for tasks nobody joined; a task already joined is fine.
pub(crate) fn join_task_if_running(t: &TaskRef) -> Result<(), Ctl> {
    let taken = t.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    match taken {
        None => Ok(()),
        Some(h) => match h.join().unwrap_or_else(|_| Err(Ctl::Fail("task panicked".into()))) {
            // nobody looked at this task's result, so the scope reports an error it returned
            Ok(Value::ErrV(e)) => Err(Ctl::Fail(format!("task returned an error: {e:?}"))),
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        },
    }
}
