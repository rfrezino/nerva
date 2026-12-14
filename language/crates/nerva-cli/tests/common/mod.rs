//! Teardown for scratch files. Included by every test binary with `mod common;`.
//!
//! Before any test runs, `TMPDIR` points at a directory private to this process under `target/tmp`; an `atexit`
//! hook removes it when the process ends, whether the tests passed, failed or panicked. Tests keep using
//! `std::env::temp_dir()` and need no cleanup of their own. A killed process (SIGKILL) skips the hook; its
//! directory then stays under `target/`, where `cargo clean` removes it.

use std::path::PathBuf;
use std::sync::OnceLock;

extern "C" {
    fn atexit(cb: extern "C" fn()) -> i32;
}

fn scratch() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("run-{}", std::process::id())))
}

extern "C" fn teardown() {
    let _ = std::fs::remove_dir_all(scratch());
}

extern "C" fn setup() {
    let _ = std::fs::create_dir_all(scratch());
    std::env::set_var("TMPDIR", scratch());
    unsafe { atexit(teardown) };
}

// runs before `main`, so before the test harness starts its threads
#[used]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(not(target_os = "macos"), link_section = ".init_array")]
static INIT: extern "C" fn() = setup;
