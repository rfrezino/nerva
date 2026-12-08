use nerva_diagnostics::{sort, Diagnostic, Report, SCHEMA_VERSION};
use serde_json::Value;

pub(crate) fn emit(json: bool, mut diags: Vec<Diagnostic>, result: Option<Value>) {
    sort(&mut diags);
    if json {
        let r = Report { schema_version: SCHEMA_VERSION, diagnostics: diags, result };
        println!("{}", serde_json::to_string_pretty(&r).unwrap());
    } else {
        diags.iter().for_each(|d| eprintln!("{d}"));
        if let Some(r) = result {
            println!("{}", serde_json::to_string_pretty(&r).unwrap());
        }
    }
}
