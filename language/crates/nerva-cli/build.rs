//! Embeds the `nerva-runtime` sources and the workspace lock file in the toolchain binary, so `nerva build --transpile`
//! can write them into the project it compiles on a machine that has no checkout (RFC-014).
use std::path::Path;

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rt = manifest.join("../nerva-runtime");
    let mut files = vec![("Cargo.toml".to_string(), rt.join("Cargo.toml"))];
    let mut srcs: Vec<_> = std::fs::read_dir(rt.join("src")).expect("nerva-runtime/src").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")).collect();
    srcs.sort();
    files.extend(srcs.into_iter().map(|p| (format!("src/{}", p.file_name().unwrap().to_string_lossy()), p)));
    files.push(("Cargo.lock".to_string(), manifest.join("../../../Cargo.lock")));
    let mut out = String::from("pub(crate) const RUNTIME_FILES: &[(&str, &str)] = &[\n");
    for (name, path) in &files {
        let path = path.canonicalize().unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        out += &format!("    ({name:?}, include_str!({:?})),\n", path.to_string_lossy());
        println!("cargo:rerun-if-changed={}", path.display());
    }
    out += "];\n";
    println!("cargo:rerun-if-changed={}", rt.join("src").display());
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("runtime_files.rs"), out).unwrap();
}
