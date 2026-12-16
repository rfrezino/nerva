//! RFC-043 thirteenth batch: `ListOps.sort_by_desc` and decimal sort keys. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.list
import std.json

type Row { id: integer, group: integer, amount: decimal }

class Lab {
  fn id(r: Row) -> integer { r.id }
  fn group(r: Row) -> integer { r.group }
  fn amount(r: Row) -> decimal { r.amount }

  fn ids(rows: List<Row>) -> text { Json.encode(map(rows, Lab.id)) }

  fn main() needs Console {
    let rows = [Row(1, 2, 3.5), Row(2, 1, 10.25), Row(3, 2, 3.50), Row(4, 1, 0.5)]
    print(Lab.ids(ListOps.sort_by_desc(rows, Lab.group)))
    print(Lab.ids(ListOps.sort_by(rows, Lab.amount)))
    print(Lab.ids(ListOps.sort_by_desc(rows, Lab.amount)))
    print(Lab.ids(ListOps.sort_by(ListOps.sort_by_desc(rows, Lab.amount), Lab.group)))
  }
}
"#;

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(tag: &str, src: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch13-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    dir
}

#[test]
fn run_and_build_agree() {
    let dir = project("run", MAIN);
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        "[1,3,2,4]",
        "[4,1,3,2]",
        "[2,1,3,4]",
        "[2,4,1,3]",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want, "{run}");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

