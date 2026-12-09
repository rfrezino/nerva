use crate::output::emit;
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, json, prog, failed, diags, .. } = c;
    if failed {
        emit(json, diags, None);
        return 1;
    }
    // program arguments are everything after a literal `--`
    nerva_interp::set_args(args.iter().skip_while(|a| *a != "--").skip(1).cloned().collect());
    match nerva_interp::run_main(&prog) {
        Ok(code) => code,
        Err((kind, m)) => {
            match kind {
                Some(k) => eprintln!("runtime error[{}]: {m}", k.as_str()),
                None => eprintln!("runtime error: {m}"),
            }
            1
        }
    }
}
