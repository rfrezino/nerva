use crate::value::*;
use nerva_parser::*;

/// Calls a C function by name (RFC-003); the runtime does the call, so generated programs make the same one.
pub(crate) fn call_foreign(f: &FnDecl, fo: &Foreign, args: Vec<Value>) -> R {
    nerva_runtime::ffi::call_foreign(&f.name, fo.lib.as_deref(), f.ret.as_ref().map(|t| t.name.as_str()), args).map_err(Ctl::from)
}
