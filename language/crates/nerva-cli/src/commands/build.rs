use super::Ctx;
use crate::{bundle, load::read_inputs, output::emit};
use std::path::{Path, PathBuf};

/// `nerva build <path> [--out=<file>] [--transpile]`: checks the program and writes a self-contained executable.
/// Without `--transpile` the executable is the runtime plus the checked sources (an interpreter inside); `--transpile`
/// is the native path (generate Rust, compile it with cargo): it finds or installs cargo first (`rust_toolchain`); the spike
/// supports a small subset (`nerva-codegen`) and says what it cannot do.
pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, diags, failed, formatted, prog, .. } = c;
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
    if args.iter().any(|a| a == "--transpile") {
        let cargo = match crate::rust_toolchain::ensure_cargo() {
            Ok(cargo) => cargo,
            Err(code) => return code,
        };
        let version = crate::rust_toolchain::rustc_version(&cargo).map_or(String::new(), |v| format!(" ({v})"));
        eprintln!("cargo: {}{version}", cargo.display());
        return match crate::transpile::build(&prog, &cargo, &out) {
            Ok(()) => {
                println!("built {} (generated Rust, native code)", out.display());
                0
            }
            Err(crate::transpile::Failure::Unsupported(m)) => {
                eprintln!("{m}. `nerva build` without --transpile still works: it embeds the interpreter.");
                2
            }
            Err(crate::transpile::Failure::Other(m)) => {
                eprintln!("{m}");
                1
            }
        };
    }
    let (inputs, _) = read_inputs(src);
    match bundle::write(&inputs, &out) {
        Ok(()) => {
            println!("built {} (runtime + sources, interpreter inside; `--transpile` generates native code for a small subset)", out.display());
            0
        }
        Err(e) => {
            eprintln!("cannot write {}: {e}", out.display());
            1
        }
    }
}
