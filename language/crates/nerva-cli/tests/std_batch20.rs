//! RFC-043 batch 20: named time zones in `DateTime`. Expected values are from the IANA rules for 2024
//! (Toronto: EST -05:00, EDT -04:00 from 2024-03-10 02:00 to 2024-11-03 02:00 local).
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.datetime

class Lab {
  fn i(r: Result<integer, text>) -> text {
    match r {
      Ok(v) => to_text(v) + "|",
      Err(e) => "err:" + e + "|",
    }
  }

  fn b(v: bool) -> text { if v { "true" } else { "false" } }

  fn main() needs Console {
    // 2024-01-15T12:00:00Z and 2024-07-15T12:00:00Z
    print(Lab.i(DateTime.zone_offset("America/Toronto", 1705320000)) + Lab.i(DateTime.zone_offset("America/Toronto", 1721044800)) + Lab.i(DateTime.zone_offset("Asia/Kolkata", 1705320000)) + Lab.i(DateTime.zone_offset("Nowhere/Land", 0)))
    print(Lab.i(DateTime.zone_to_unix("America/Toronto", "2024-07-15T08:00:00")) + Lab.i(DateTime.zone_to_unix("America/Toronto", "2024-03-10T02:30:00")) + Lab.i(DateTime.zone_to_unix("America/Toronto", "2024-11-03T01:30:00")) + Lab.i(DateTime.zone_to_unix("UTC", "2024-07-15")))
    print(Lab.b(DateTime.zone_valid("Europe/Paris")) + Lab.b(DateTime.zone_valid("Paris")))
  }
}
"#;

fn run(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = std::env::temp_dir().join("nerva-std-batch20");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    let want = "-18000|-14400|19800|err:unknown time zone `Nowhere/Land`|\n1721044800|err:2024-03-10T02:30:00 does not exist in America/Toronto (clocks skip it)|1730611800|err:a local time is YYYY-MM-DDTHH:MM:SS|\ntruefalse\n";
    assert_eq!(out, want, "{out}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}
