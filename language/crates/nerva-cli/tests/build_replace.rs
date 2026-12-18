//! `nerva build` replaces an existing output with a new file, never rewriting it in place (a running copy of the
//! old binary must survive a rebuild).
#![cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::process::Command;

#[test]
fn rebuild_replaces_the_file_instead_of_rewriting_it() {
    let nerva = env!("CARGO_BIN_EXE_nerva");
    let hello = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples/words");
    let dir = std::env::temp_dir().join(format!("nerva-build-replace"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("hello-bin");
    let build = || assert!(Command::new(nerva).args(["build", hello, &format!("--out={}", out.display())]).status().unwrap().success());
    build();
    let first = std::fs::metadata(&out).unwrap().ino();
    build();
    assert_ne!(first, std::fs::metadata(&out).unwrap().ino(), "second build rewrote the same file in place");
    let run = Command::new(&out).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "the\nquick\nbrown\nfox\njumps\nover\nthe\nlazy\ndog");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "temp file left behind");
    let _ = std::fs::remove_dir_all(&dir);
}

mod common;
