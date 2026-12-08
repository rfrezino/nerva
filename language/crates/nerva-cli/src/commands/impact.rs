use crate::load::user_files;
use crate::output::emit;
use super::Ctx;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, json, prog, failed, diags, .. } = c;
    let flag = |p: &str| args.iter().find_map(|a| a.strip_prefix(p).map(String::from));
    let Some(changed) = flag("--changed=") else {
        eprintln!("impact needs --changed=<symbol,...>");
        return 2;
    };
    let changed: Vec<String> = changed.split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    let user = user_files(&prog);
    let report = (!failed).then(|| serde_json::to_value(nerva_check::graph::impact(&user, &nerva_check::graph::build(&user), &changed)).unwrap());
    emit(json, diags, report);
    failed as i32
}
