//! Self-contained executables. `nerva build` copies this very binary and appends the checked program's
//! sources plus a trailer; at startup a binary that finds the trailer runs that program instead of the CLI.
//! Shortcut: the payload is source text re-parsed at start (milliseconds) and run by the interpreter, so the
//! result is a portable single file, not native code. Upgrade with the Cranelift backend (RFC-014), which
//! replaces the payload but keeps this container.
use crate::load::{parse_inputs, Input};
use std::io::{Read, Seek, SeekFrom, Write};

const MAGIC: &[u8; 8] = b"NERVAPK1";

fn payload(exe: &std::path::Path) -> Option<Vec<Input>> {
    let mut f = std::fs::File::open(exe).ok()?;
    let len = f.seek(SeekFrom::End(0)).ok()?;
    if len < 16 {
        return None;
    }
    f.seek(SeekFrom::End(-16)).ok()?;
    let mut tail = [0u8; 16];
    f.read_exact(&mut tail).ok()?;
    if &tail[8..] != MAGIC {
        return None;
    }
    let n = u64::from_le_bytes(tail[..8].try_into().ok()?);
    if n > len - 16 {
        return None;
    }
    f.seek(SeekFrom::End(-16 - n as i64)).ok()?;
    let mut buf = vec![0u8; n as usize];
    f.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

/// `Some(exit code)` when this executable carries a program, which it then runs.
pub(crate) fn run_embedded() -> Option<i32> {
    let inputs = payload(&std::env::current_exe().ok()?)?;
    let (raw, diags, _) = parse_inputs(&inputs);
    if let Some(d) = diags.first() {
        eprintln!("embedded program is invalid: {} {}", d.code, d.message);
        return Some(1);
    }
    nerva_interp::set_args(std::env::args().skip(1).collect());
    Some(match nerva_interp::run_main(&nerva_parser::lower(&raw)) {
        Ok(code) => code,
        Err((kind, m)) => {
            match kind {
                Some(k) => eprintln!("runtime error[{}]: {m}", k.as_str()),
                None => eprintln!("runtime error: {m}"),
            }
            1
        }
    })
}

pub(crate) fn write(inputs: &[Input], out: &std::path::Path) -> std::io::Result<()> {
    let json = serde_json::to_vec(inputs).map_err(std::io::Error::other)?;
    let mut bytes = std::fs::read(std::env::current_exe()?)?;
    bytes.extend_from_slice(&json);
    bytes.extend_from_slice(&(json.len() as u64).to_le_bytes());
    bytes.extend_from_slice(MAGIC);
    // Write beside the target and rename over it: rewriting the file in place would kill a copy of the same
    // binary that is still running (macOS) and hands out a half-written executable if the build is interrupted.
    let tmp = out.with_extension(format!("tmp-{}", std::process::id()));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(0o755))?;
    }
    drop(f);
    std::fs::rename(&tmp, out).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}
