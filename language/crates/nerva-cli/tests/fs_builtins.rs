use std::process::Command;

/// The same built-ins against the real disk (`run` is host mode; tests only see `MemFs`).
#[test]
fn run_uses_the_real_filesystem() {
    let root = std::env::temp_dir().join(format!("nerva-fs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("proj")).unwrap();
    let work = root.join("work");
    std::fs::write(
        root.join("proj/main.nrv"),
        r#"class Main {
  fn main() -> integer needs Args, Filesystem, Console {
    let d = join_text(args(), "")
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
      Ok(l) => join_text(l, ","),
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
