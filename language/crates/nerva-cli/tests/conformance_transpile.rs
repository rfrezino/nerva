//! The `run` cases of the conformance suite through `build --transpile`: what the Rust backend takes must behave exactly like
//! the interpreter (RFC-014). Unsupported programs are listed by the harness, not failed.
use std::path::Path;

#[test]
fn transpiled_run_cases_match_the_interpreter() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases");
    let p = nerva_conformance::run_parity(Path::new(env!("CARGO_BIN_EXE_nerva")), &cases);
    assert!(p.mismatched.is_empty(), "mismatching: {:#?}", p.mismatched);
    assert!(p.supported >= 8, "only {} run cases were built natively; unsupported: {:#?}", p.supported, p.unsupported);
}
