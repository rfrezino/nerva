use crate::output::emit;
use std::path::Path;
use super::Ctx;
use serde_json::json;

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { path, json, sources, failed, diags, .. } = c;
    let mut changed = 0;
    for (name, src) in &sources {
        if let Ok(out) = nerva_fmt::format(name, src) {
            if &out != src {
                let file = if Path::new(path).is_dir() { Path::new(path).join(name) } else { Path::new(path).to_path_buf() };
                if std::fs::write(&file, out).is_ok() {
                    changed += 1;
                }
            }
        }
    }
    emit(json, diags, Some(json!({ "formatted": changed })));
    failed as i32
}
