use crate::load::user_files;
use crate::output::emit;
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { json, prog, failed, diags, .. } = c;
    let result = (!failed).then(|| serde_json::to_value(nerva_check::graph::build(&user_files(&prog))).unwrap());
    emit(json, diags, result);
    failed as i32
}
