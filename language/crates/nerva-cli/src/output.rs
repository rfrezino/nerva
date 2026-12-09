use nerva_diagnostics::{sort, Diagnostic, Report, SCHEMA_VERSION};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set by `check --watch`: one compact JSON line per run, and a summary line in text mode.
static STREAM: AtomicBool = AtomicBool::new(false);

pub(crate) fn stream_mode() {
    STREAM.store(true, Ordering::Relaxed);
}

pub(crate) fn emit(json: bool, mut diags: Vec<Diagnostic>, result: Option<Value>) {
    sort(&mut diags);
    let stream = STREAM.load(Ordering::Relaxed);
    if json {
        let r = Report { schema_version: SCHEMA_VERSION, diagnostics: diags, result };
        println!("{}", if stream { serde_json::to_string(&r) } else { serde_json::to_string_pretty(&r) }.unwrap());
    } else {
        diags.iter().for_each(|d| eprintln!("{d}"));
        if stream {
            let errors = diags.iter().filter(|d| d.is_error()).count();
            eprintln!("checked: {errors} error(s), {} warning(s)", diags.iter().filter(|d| d.severity == "warning").count());
        }
        if let Some(r) = result {
            println!("{}", serde_json::to_string_pretty(&r).unwrap());
        }
    }
}
