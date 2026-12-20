use super::Ctx;
use crate::{bundle, load::read_inputs, output::emit};
use std::path::{Path, PathBuf};

/// `nerva build <path> [--out=<file>] [--transpile]`: checks the program and writes a self-contained executable.
/// Without `--transpile` the executable is the runtime plus the checked sources (an interpreter inside); `--transpile`
/// is the native path (generate Rust, compile it): it finds or installs cargo first (`rust_toolchain`), and generating code is not built yet.
pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, diags, failed, formatted, .. } = c;
    if !json && !formatted.is_empty() {
        eprintln!("formatted: {}", formatted.join(", "));
    }
    if failed {
        emit(json, diags, None);
        return 1;
    }
    if args.iter().any(|a| a == "--transpile") {
        match crate::rust_toolchain::ensure_cargo() {
            Ok(cargo) => {
                let version = crate::rust_toolchain::rustc_version(&cargo).map_or(String::new(), |v| format!(" ({v})"));
                eprintln!("cargo: {}{version}", cargo.display());
            }
            Err(code) => return code,
        }
        eprintln!("`nerva build --transpile` is not built yet: it will generate Rust from the checked program and compile it (RFC-014). `nerva build` without the flag writes the runtime plus the sources.");
        return 2;
    }
    let src = Path::new(path);
    let out = args.iter().find_map(|a| a.strip_prefix("--out=")).map(PathBuf::from).unwrap_or_else(|| {
        let base = src.canonicalize().unwrap_or_else(|_| src.to_path_buf());
        PathBuf::from(base.file_stem().map_or("app".into(), |s| s.to_string_lossy().into_owned()))
    });
    let (inputs, _) = read_inputs(src);
    match bundle::write(&inputs, &out) {
        Ok(()) => {
            println!("built {} (runtime + sources, interpreter inside; `--transpile` for native code is not built yet)", out.display());
            0
        }
        Err(e) => {
            eprintln!("cannot write {}: {e}", out.display());
            1
        }
    }
}
