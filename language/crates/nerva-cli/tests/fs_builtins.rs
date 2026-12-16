use std::process::Command;

/// The same built-ins against the real disk (`run` is host mode; tests only see `MemFs`).
#[test]
fn run_uses_the_real_filesystem() {
    let root = std::env::temp_dir().join(format!("nerva-fs"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("proj")).unwrap();
    let work = root.join("work");
    std::fs::write(
        root.join("proj/main.nrv"),
        r#"import std.text

class Main {
  fn main() -> integer needs Args, Filesystem, Console {
    let d = TextOps.join(args(), "")
    let _r1 = create_dir(d)
    let _r2 = write_file(d + "/b", "bb")
    let _r3 = append_file(d + "/b", "cc")
    let _r4 = write_file(d + "/a", "")
    let _r5 = rename(d + "/a", d + "/c")
    let _r6 = touch(d + "/t")
    let _r7 = copy_file(d + "/b", d + "/e")
    let _r8 = remove_file(d + "/e")
    out(Main.listing(d) + path_kind(d) + path_kind(d + "/zz"))
    0
  }

  fn listing(d: text) -> text needs Filesystem {
    match list_dir(d) {
      Ok(l) => TextOps.join(l, ","),
      Err(e) => e,
    }
  }
}
"#,
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("run").arg(root.join("proj")).arg("--").arg(&work).output().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "b,c,tdirnone");
}

mod common;

/// `write_file` replaces the file whole (temp + rename): the new content is there, the mode is kept, no temp file is left.
#[test]
fn write_file_replaces_atomically_and_keeps_the_mode() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join("nerva-fs-atomic");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("proj")).unwrap();
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("f"), "old old old").unwrap();
    std::fs::set_permissions(work.join("f"), std::fs::Permissions::from_mode(0o640)).unwrap();
    std::fs::write(
        root.join("proj/main.nrv"),
        r#"import std.text

class Main {
  fn main() -> integer needs Args, Filesystem {
    let d = TextOps.join(args(), "")
    let _r = write_file(d + "/f", "new")
    0
  }
}
"#,
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("run").arg(root.join("proj")).arg("--").arg(&work).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read_to_string(work.join("f")).unwrap(), "new");
    assert_eq!(std::fs::metadata(work.join("f")).unwrap().permissions().mode() & 0o777, 0o640);
    assert_eq!(std::fs::read_dir(&work).unwrap().count(), 1, "a temp file was left behind");
    let _ = std::fs::remove_dir_all(&root);
}
