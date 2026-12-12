//! `nerva check --watch`: poll the sources and re-run the check when they change.
use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// (number of files, newest modification time) over the `.nrv` files and `nerva.toml` of a project.
/// Counting catches deletions that the newest time would miss.
/// shortcut: files of `nerva.toml` packages outside the project directory are not watched, add them if that bites.
fn stamp(path: &Path) -> (usize, SystemTime) {
    fn walk(p: &Path, acc: &mut (usize, SystemTime)) {
        let Ok(rd) = std::fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if path.is_dir() {
                if !name.starts_with('.') {
                    walk(&path, acc);
                }
            } else if name.ends_with(".nrv") || name.ends_with(".nrvt") || name == "nerva.toml" {
                acc.0 += 1;
                acc.1 = acc.1.max(e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH));
            }
        }
    }
    let mut acc = (0, SystemTime::UNIX_EPOCH);
    if path.is_dir() {
        walk(path, &mut acc);
    } else if let Ok(m) = std::fs::metadata(path) {
        acc = (1, m.modified().unwrap_or(SystemTime::UNIX_EPOCH));
    }
    acc
}

/// Runs `run_once` now and again whenever the sources under `path` change. Never returns; stop it with Ctrl-C.
pub(crate) fn watch(path: &Path, mut run_once: impl FnMut() -> i32) -> ! {
    crate::output::stream_mode();
    let mut seen = stamp(path);
    loop {
        run_once();
        std::io::stdout().flush().ok();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let now = stamp(path);
            if now != seen {
                seen = now;
                break;
            }
        }
    }
}
