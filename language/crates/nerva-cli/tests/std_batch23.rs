//! RFC-043 batch 23: `Map` and `Set` are persistent trees. A 30000-entry build stays correct, and an older value is unchanged by a later update.
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.map
import std.set

class Big {
  fn fill(m: Map<integer, integer>, i: integer, n: integer) -> Map<integer, integer> {
    if i >= n { m } else { Big.fill(MapOps.set(m, i, i * 2), i + 1, n) }
  }

  fn main() needs Console {
    let m = Big.fill(MapOps.new(), 0, 30000)
    let m2 = MapOps.remove(MapOps.set(m, 5, -1), 6)
    print(to_text(MapOps.count(m)) + " " + to_text(MapOps.count(m2)))
    print(match MapOps.get(m, 5) { Some(v) => to_text(v), None => "none" } + " " + match MapOps.get(m2, 5) { Some(v) => to_text(v), None => "none" } + " " + match MapOps.get(m2, 6) { Some(v) => to_text(v), None => "none" })
    let a = SetOps.add(SetOps.add(SetOps.new(), 1), 2)
    let b = SetOps.add(SetOps.add(SetOps.new(), 2), 3)
    print(to_text(SetOps.count(SetOps.union(a, b))) + " " + to_text(SetOps.count(SetOps.difference(a, b))) + " " + to_text(SetOps.count(a)))
  }
}
"#;

#[test]
fn a_big_map_and_an_older_version_stay_correct() {
    let dir = std::env::temp_dir().join("nerva-std-batch23");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    let o = Command::new(BIN).arg("run").arg(&dir).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "30000 29999\n10 -1 none\n3 1 2\n");
    let _ = std::fs::remove_dir_all(&dir);
}
