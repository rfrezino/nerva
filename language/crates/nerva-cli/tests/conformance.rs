use std::path::Path;

#[test]
fn conformance_suite_passes() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases");
    let s = nerva_conformance::run_suite(Path::new(env!("CARGO_BIN_EXE_nerva")), &cases);
    assert!(s.total > 0, "no conformance cases found");
    assert!(s.failed.is_empty(), "{:#?}", s.failed);
}

mod common;
