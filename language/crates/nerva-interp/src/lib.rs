//! Tree-walking interpreter (RFC-014 stage 0). Runs only programs the checker accepted, so type
//! and capability errors are not re-checked here.
mod config {
    pub(crate) use nerva_runtime::config::*;
}
mod coverage;
mod ffi;
mod interp;
mod ops;
mod pattern;
mod run;
mod s3;
mod value;

pub use interp::io::set_args;
pub use interp::{Failure, Site};
pub use coverage::{Coverage, FileCoverage, Metric, Miss};
pub use run::{run_main, run_tests, run_tests_cov, TestOutcome};
pub use value::{ErrorKind, Value};
