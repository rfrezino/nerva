use super::Ctx;
use crate::{bundle, load::read_inputs, output::emit};
use std::path::{Path, PathBuf};

/// `nerva build <path> [--out=<file>]`: checks the program and writes a self-contained executable.
pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, diags, failed, formatted, .. } = c;
    if !json && !formatted.is_empty() {
        eprintln!("formatted: {}", formatted.join(", "));
    }
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let src = Path::new(path);
    let out = args.iter().find_map(|a| a.strip_prefix("--out=")).map(PathBuf::from).unwrap_or_else(|| {
        let base = src.canonicalize().unwrap_or_else(|_| src.to_path_buf());
        PathBuf::from(base.file_stem().map_or("app".into(), |s| s.to_string_lossy().into_owned()))
    });
    let (inputs, _) = read_inputs(src);
    match bundle::write(&inputs, &out) {
        Ok(()) => {
            println!("built {}", out.display());
            0
        }
        Err(e) => {
            eprintln!("cannot write {}: {e}", out.display());
            1
        }
    }
}
