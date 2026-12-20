//! `nerva build --transpile` (RFC-014, spike): generate a Cargo project from the checked program, build it in release mode
//! and copy the binary. The project depends on `nerva-runtime` by path (`NERVA_RUNTIME_PATH`, default the copy this toolchain
//! was built from); embedding the runtime in the toolchain is later work. All projects share one target directory, so the
//! runtime's dependencies compile once.
use nerva_parser::Program;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub(crate) enum Failure {
    /// The program uses something the backend does not generate yet (exit 2).
    Unsupported(String),
    /// Anything else: cargo failed, a file could not be written (exit 1).
    Other(String),
}

fn runtime_path() -> PathBuf {
    std::env::var_os("NERVA_RUNTIME_PATH").filter(|p| !p.is_empty()).map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../nerva-runtime"), PathBuf::from)
}

pub(crate) fn build(prog: &Program, cargo: &Path, out: &Path) -> Result<(), Failure> {
    let rt = runtime_path().canonicalize().map_err(|e| Failure::Other(format!("cannot find nerva-runtime (set NERVA_RUNTIME_PATH): {e}")))?;
    let project = nerva_codegen::generate(prog, &rt.to_string_lossy()).map_err(|u| Failure::Unsupported(u.to_string()))?;
    let root = std::env::temp_dir().join("nerva-transpile");
    let id = hex::encode(&Sha256::digest(format!("{}\n{}", project.cargo_toml, project.main_rs))[..8]);
    // one package name per project: they share a target directory, and so must not share a binary
    let package = format!("nerva-app-{id}");
    let project = nerva_codegen::Project { cargo_toml: project.cargo_toml.replace("name = \"nerva-app\"", &format!("name = \"{package}\"")), ..project };
    let dir = root.join(&id);
    let io = |what: &str, e: std::io::Error| Failure::Other(format!("{what}: {e}"));
    std::fs::create_dir_all(dir.join("src")).map_err(|e| io("cannot create the project", e))?;
    std::fs::write(dir.join("Cargo.toml"), &project.cargo_toml).map_err(|e| io("cannot write Cargo.toml", e))?;
    std::fs::write(dir.join("src/main.rs"), &project.main_rs).map_err(|e| io("cannot write src/main.rs", e))?;
    // the repository's lock file pins the versions the runtime was tested with
    if let Some(lock) = rt.ancestors().map(|a| a.join("Cargo.lock")).find(|l| l.is_file()) {
        let _ = std::fs::copy(lock, dir.join("Cargo.lock"));
    }
    let target = root.join("target");
    eprintln!("nerva: compiling generated Rust in {} (the first build also compiles the runtime's dependencies)", dir.display());
    let started = Instant::now();
    let o = crate::rust_toolchain::command(cargo)
        .args(["build", "--release", "--quiet", "--manifest-path"])
        .arg(dir.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &target)
        .output()
        .map_err(|e| Failure::Other(format!("cannot run cargo: {e}")))?;
    if !o.status.success() {
        return Err(Failure::Other(format!("cargo failed (generated Rust, errors are not mapped to Nerva source yet):\n{}", String::from_utf8_lossy(&o.stderr))));
    }
    eprintln!("nerva: compiled in {:.1}s", started.elapsed().as_secs_f64());
    std::fs::copy(target.join("release").join(&package), out).map_err(|e| io(&format!("cannot write {}", out.display()), e))?;
    Ok(())
}
