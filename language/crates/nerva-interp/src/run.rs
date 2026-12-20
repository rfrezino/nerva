use crate::interp::{items, Failure, Interp, Side, Site};
use crate::value::*;
use nerva_parser::*;
use serde::Serialize;
use crate::coverage::{self, Coverage};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[derive(Serialize, Debug)]
pub struct TestOutcome {
    /// `<file>::<name>`, unique across the program (see `TestDecl::id`).
    pub id: String,
    pub file: String,
    pub line: u32,
    pub name: String,
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The same facts as `message`, structured: where it failed, what each side was, which row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

/// Consecutive repeats become `name (x N)`, as Python folds "previous line repeated"; at most 12 entries stay.
fn collapse(frames: Vec<String>) -> Vec<String> {
    let mut out: Vec<(String, usize)> = vec![];
    for f in frames {
        match out.last_mut() {
            Some((n, c)) if *n == f => *c += 1,
            _ => out.push((f, 1)),
        }
    }
    let more = out.len().saturating_sub(12);
    let mut lines: Vec<String> = out.into_iter().take(12).map(|(n, c)| if c > 1 { format!("{n} (x{c})") } else { n }).collect();
    if more > 0 {
        lines.push(format!("... {more} more"));
    }
    lines
}

/// Where an `Err` was created and the `?` it passed through; at most 12 hops are listed.
fn trail_lines(origin: &Site, propagated: &[Site]) -> String {
    let mut out = format!("  created at {}:{}:{} in {}", origin.file, origin.line, origin.col, origin.function);
    for s in propagated.iter().take(12) {
        out += &format!("\n  propagated by ? in {} ({}:{}:{})", s.function, s.file, s.line, s.col);
    }
    if propagated.len() > 12 {
        out += &format!("\n  ... {} more", propagated.len() - 12);
    }
    out
}

/// The multi-line text of a failure: location, the assertion, both sides, the row, and the test.
fn describe(t: &TestDecl, f: &Failure) -> String {
    let mut out = match &f.error {
        Some(e) => format!("test stopped on error[{}]: {e}\n  at {}:{}:{}", f.kind, f.file, f.line, f.col),
        None => format!("assertion failed: {}:{}:{}{}", f.file, f.line, f.col, f.message.as_ref().map(|m| format!(": {m}")).unwrap_or_default()),
    };
    if let Some(src) = &f.source {
        // underline the statement: from its column to the end of the line
        let width = src.chars().count().saturating_sub(f.col as usize - 1);
        out += &format!("\n{}", nerva_diagnostics::snippet(f.line, f.col, src, width));
    } else if f.error.is_none() {
        out += &format!("\n  assert {}", f.assertion);
    }
    if !f.trace.is_empty() {
        out += &format!("\n  raised in {}", f.trace.join(", called from "));
    }
    if let Some(o) = &f.origin {
        out += &format!("\n{}", trail_lines(o, &f.propagated));
    }
    if let (Some(l), Some(r)) = (&f.left, &f.right) {
        let side = |s: &Side| if s.source == s.value { s.value.clone() } else { format!("{} = {}", s.source, s.value) };
        out += &format!("\n    left : {}\n    right: {}", side(l), side(r));
    }
    if !f.row.is_empty() {
        let idx = t.row.as_ref().map_or(0, |r| r.index);
        out += &format!("\n  row {idx}: {}", f.row.iter().map(|b| format!("{} = {}", b.name, b.value)).collect::<Vec<_>>().join(", "));
    }
    let head = f.function.as_ref().map(|n| format!("fn {n} ")).unwrap_or_default();
    out + &format!("\n  test {head}{}", nerva_parser::quote_text(&t.name))
}

/// Deepest recursion of the main and test threads. Nerva has no `while`, so a loop over unbounded data is
/// a recursive function; the cap stays a guard against runaway recursion, not a ceiling on file sizes.
const MAX_DEPTH: usize = 20_000;
const STACK_BYTES: usize = 3 << 30; // reserved address space; only the pages a program touches are committed

fn on_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| match std::thread::Builder::new().stack_size(STACK_BYTES).spawn_scoped(s, f) {
        Ok(h) => h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
        Err(_) => panic!("cannot reserve the interpreter stack"),
    })
}

/// Runs tests in declaration order; `only` limits them by id.
/// `sources` are (file name, text) pairs; a failure quotes its line from them.
pub fn run_tests(p: &Program, only: Option<&[String]>, sources: &[(String, String)]) -> Vec<TestOutcome> {
    run_tests_cov(p, only, sources, false).0
}

/// `run_tests`, and with `cov` the coverage the tests that ran reached in the user's files (RFC-031).
pub fn run_tests_cov(p: &Program, only: Option<&[String]>, sources: &[(String, String)], cov: bool) -> (Vec<TestOutcome>, Option<Coverage>) {
    on_big_stack(|| run_tests_here(p, only, sources, cov))
}

fn run_tests_here(p: &Program, only: Option<&[String]>, sources: &[(String, String)], cov: bool) -> (Vec<TestOutcome>, Option<Coverage>) {
    let arc = Arc::new(p.clone());
    let hits = cov.then(|| Arc::new(Mutex::new(HashSet::new())));
    let results = items(&arc)
        .filter_map(|i| if let Item::Test(t) = i { Some(t) } else { None })
        .filter(|t| only.is_none_or(|o| o.contains(&t.id())))
        .map(|t| {
            let mut it = Interp::new(&arc, false);
            it.max_depth = MAX_DEPTH;
            it.prog = Some(arc.clone());
            it.set_cov(hits.clone());
            it.row_names = t.row.as_ref().map(|r| r.names.clone()).unwrap_or_default();
            let fail = |it: &mut Interp, error: Option<(ErrorKind, String)>| {
                let mut f = it.failure.take().unwrap_or_else(|| Failure { line: t.pos.line, col: t.pos.col, ..Failure::default() });
                f.file = t.file.clone();
                f.function = t.func.clone();
                // an Err built in the test body has no function to name a file
                if let Some(o) = f.origin.as_mut().filter(|o| o.file.is_empty()) {
                    o.file = t.file.clone();
                }
                if error.is_some() {
                    // a runtime error: point at the test statement that was running, and name the functions it passed through
                    if let Some(p) = it.stmt_pos {
                        (f.line, f.col) = (p.line, p.col);
                    }
                    f.trace = collapse(std::mem::take(&mut it.trace));
                }
                if let Some((k, m)) = error {
                    f.kind = k.as_str().into();
                    f.error = Some(m);
                }
                f.source = sources.iter().find(|(n, _)| *n == f.file).and_then(|(_, s)| s.lines().nth(f.line.saturating_sub(1) as usize)).map(|l| l.trim_end().to_string());
                TestOutcome { id: t.id(), file: t.file.clone(), line: t.pos.line, name: t.name.clone(), status: "fail", message: Some(describe(t, &f)), failure: Some(f) }
            };
            match it.test_body(&t.body) {
                Ok(_) => TestOutcome { id: t.id(), file: t.file.clone(), line: t.pos.line, name: t.name.clone(), status: "pass", message: None, failure: None },
                Err(Ctl::Fail(..)) if it.failure.is_some() => fail(&mut it, None),
                Err(Ctl::Fail(k, m)) => fail(&mut it, Some((k, m))),
                Err(Ctl::Ret(_) | Ctl::Continue | Ctl::Break | Ctl::Tail(..)) => fail(&mut it, Some((ErrorKind::Internal, "unexpected early return".into()))),
            }
        })
        .collect();
    let coverage = hits.map(|h| coverage::report(&arc, &h.lock().unwrap_or_else(|e| e.into_inner())));
    (results, coverage)
}

/// Runs `fn main()` against the real machine. An integer result (bare or inside `Ok`) is the exit status.
/// An `Err` carries the runtime error kind, or `None` when the program itself returned an error.
pub fn run_main(p: &Program) -> Result<i32, (Option<ErrorKind>, String)> {
    on_big_stack(|| run_main_here(p))
}

fn run_main_here(p: &Program) -> Result<i32, (Option<ErrorKind>, String)> {
    let arc = Arc::new(p.clone());
    let mut it = Interp::new(&arc, true);
    it.max_depth = MAX_DEPTH;
    it.prog = Some(arc.clone());
    let app = items(p).find_map(|i| if let Item::Application(a) = i { Some(a) } else { None });
    // without an application, the entry is the class function named `main` (e.g. `Hello.main`)
    // (E0612 makes two candidates an error, so the sorted first is the only one in a checked program)
    let default = nerva_parser::entry_candidates(p).first().map_or("main", |(_, d)| d.name.as_str());
    let started;
    let entry = match app {
        Some(a) => {
            for b in &a.binds {
                it.bindings.insert(b.contract.clone(), b.implementation.clone());
            }
            started = a.start_fn();
            started.as_deref().unwrap_or(default)
        }
        None => default,
    };
    match it.call(entry, vec![]) {
        Ok(v @ Value::ErrV(_)) => {
            let Value::ErrV(e) = &v else { unreachable!() };
            let mut msg = format!("main returned an error: {e:?}");
            if let Some((o, p)) = it.trail_for(&v) {
                msg += &format!("\n{}", trail_lines(&o, &p));
            }
            Err((None, msg))
        }
        Ok(Value::Int(n)) => Ok(n as i32),
        Ok(Value::OkV(v)) => Ok(if let Value::Int(n) = *v { n as i32 } else { 0 }),
        Ok(_) => Ok(0),
        Err(Ctl::Fail(k, m)) => Err((Some(k), m)),
        Err(Ctl::Ret(_) | Ctl::Continue | Ctl::Break | Ctl::Tail(..)) => Err((Some(ErrorKind::Internal), "unexpected early return".into())),
    }
}

/// `join`: waits for the task and yields what its function returned.
pub(crate) fn join_task(t: &TaskRef) -> R {
    let handle = t.0.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or_else(|| Ctl::Fail(ErrorKind::Task, "task was already joined".into()))?;
    handle.join().unwrap_or_else(|_| Err(RtError::new(ErrorKind::Task, "task panicked".into()))).map_err(Ctl::from)
}

/// Used by `scope` for tasks nobody joined; a task already joined is fine.
pub(crate) fn join_task_if_running(t: &TaskRef) -> Result<(), Ctl> {
    let taken = t.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    match taken {
        None => Ok(()),
        Some(h) => match h.join().unwrap_or_else(|_| Err(RtError::new(ErrorKind::Task, "task panicked".into()))).map_err(Ctl::from) {
            // nobody looked at this task's result, so the scope reports an error it returned
            Ok(Value::ErrV(e)) => Err(Ctl::Fail(ErrorKind::Task, format!("task returned an error: {e:?}"))),
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        },
    }
}
