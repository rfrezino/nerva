//! `nerva build --transpile` (RFC-014, spike): generate a Cargo project from the checked program, build it in release mode
//! and copy the binary. The project depends on `nerva-runtime` by path: the sources embedded in this toolchain (written under
//! the temp directory once), or the directory in `NERVA_RUNTIME_PATH` (to try a change to the runtime). All projects share one
//! target directory, so the runtime's dependencies compile once.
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

include!(concat!(env!("OUT_DIR"), "/runtime_files.rs"));

/// The runtime directory to depend on, and the lock file that pins its dependencies. A directory named by
/// `NERVA_RUNTIME_PATH` wins; otherwise the embedded sources are written under `root` (named by their hash, so a toolchain
/// with a different runtime never reuses an old copy).
fn runtime(root: &Path) -> Result<(PathBuf, Option<String>), Failure> {
    if let Some(p) = std::env::var_os("NERVA_RUNTIME_PATH").filter(|p| !p.is_empty()) {
        let rt = PathBuf::from(p).canonicalize().map_err(|e| Failure::Other(format!("NERVA_RUNTIME_PATH: {e}")))?;
        let lock = rt.ancestors().map(|a| a.join("Cargo.lock")).find(|l| l.is_file()).and_then(|l| std::fs::read_to_string(l).ok());
        return Ok((rt, lock));
    }
    let id = hex::encode(&Sha256::digest(RUNTIME_FILES.iter().map(|(n, c)| format!("{n}\n{c}")).collect::<String>())[..8]);
    let dir = root.join(format!("runtime-{id}"));
    if !dir.join("Cargo.toml").is_file() {
        for (name, body) in RUNTIME_FILES.iter().filter(|(n, _)| *n != "Cargo.lock") {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap_or(&dir)).and_then(|_| std::fs::write(&path, body)).map_err(|e| Failure::Other(format!("cannot write {}: {e}", path.display())))?;
        }
    }
    let lock = RUNTIME_FILES.iter().find(|(n, _)| *n == "Cargo.lock").map(|(_, c)| c.to_string());
    Ok((dir, lock))
}

pub(crate) fn build(prog: &Program, cargo: &Path, out: &Path) -> Result<(), Failure> {
    let root = std::env::temp_dir().join("nerva-transpile");
    let (rt, lock) = runtime(&root)?;
    let project = nerva_codegen::generate(prog, &rt.to_string_lossy()).map_err(|u| Failure::Unsupported(u.to_string()))?;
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
    if let Some(lock) = lock {
        let _ = std::fs::write(dir.join("Cargo.lock"), lock);
    }
    let target = root.join("target");
    eprintln!("nerva: compiling generated Rust in {} (the first build also compiles the runtime's dependencies)", dir.display());
    let started = Instant::now();
    let o = crate::rust_toolchain::command(cargo)
        .args(["build", "--release", "--message-format=json", "--manifest-path"])
        .arg(dir.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &target)
        .output()
        .map_err(|e| Failure::Other(format!("cannot run cargo: {e}")))?;
    if !o.status.success() {
        return Err(Failure::Other(explain_failure(&String::from_utf8_lossy(&o.stdout), &String::from_utf8_lossy(&o.stderr), &project.main_rs)));
    }
    eprintln!("nerva: compiled in {:.1}s", started.elapsed().as_secs_f64());
    // a new file, not an overwrite: macOS kills a binary rewritten in place (its code signature goes stale)
    let _ = std::fs::remove_file(out);
    std::fs::copy(target.join("release").join(&package), out).map_err(|e| io(&format!("cannot write {}", out.display()), e))?;
    Ok(())
}

/// A cargo failure as a Nerva message: the first rustc error in the generated `main.rs`, with the Nerva position it came from.
/// Generated code that does not compile is a bug of `--transpile`, not of the program, and the message says so.
fn explain_failure(json_lines: &str, stderr: &str, main_rs: &str) -> String {
    for line in json_lines.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let m = &v["message"];
        if v["reason"] != "compiler-message" || m["level"] != "error" {
            continue;
        }
        let span = m["spans"].as_array().into_iter().flatten().find(|s| s["is_primary"] == true && s["file_name"].as_str().is_some_and(|f| f.ends_with("main.rs")));
        let rust_line = span.and_then(|s| s["line_start"].as_u64()).unwrap_or(0) as usize;
        let at = nerva_codegen::locate(main_rs, rust_line).map_or(String::from("an unknown position"), |p| p);
        return format!("internal error: the Rust generated for {at} did not compile (a bug in `--transpile`, not in your program): {}", m["message"].as_str().unwrap_or("?"));
    }
    format!("cargo failed:\n{stderr}")
}

#[cfg(test)]
mod tests {
    use super::explain_failure;

    #[test]
    fn a_rustc_error_names_the_nerva_position() {
        let json = r#"{"reason":"compiler-artifact"}
{"reason":"compiler-message","message":{"level":"error","message":"cannot find function `print`","spans":[{"is_primary":true,"file_name":"src/main.rs","line_start":4}]}}"#;
        let main_rs = "// nerva: app.nrv:2:6\nfn f() {}\n// nerva: app.nrv:3:5\nlet x = core::print();\n";
        let m = explain_failure(json, "", main_rs);
        assert!(m.contains("app.nrv:3:5") && m.contains("cannot find function `print`") && m.contains("not in your program"), "{m}");
        assert!(explain_failure("", "boom", main_rs).contains("boom"));
    }
}
