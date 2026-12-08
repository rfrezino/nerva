use crate::output::emit;
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { json, prog, failed, diags, .. } = c;
    if failed {
        emit(json, diags, None);
        return 1;
    }
    match nerva_interp::run_main(&prog) {
        Ok(()) => 0,
        Err(m) => {
            eprintln!("runtime error: {m}");
            1
        }
    }
}
