//! RFC-043 batch 19: `TextOps.parse_bool` and decimal `sum_decimal`, `min_decimal`, `max_decimal` in `NumOps`.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.text
import std.num
import std.fmt

class Lab {
  fn t(r: Result<bool, text>) -> text {
    match r {
      Ok(v) => if v { "yes|" } else { "no|" },
      Err(e) => "err:" + e + "|",
    }
  }

  fn f(v: decimal) -> text {
    match FmtOps.fixed(v, 2) {
      Ok(t) => t + "|",
      Err(e) => e,
    }
  }

  fn d(r: Result<decimal, text>) -> text {
    match r {
      Ok(v) => Lab.f(v),
      Err(e) => "err:" + e + "|",
    }
  }

  fn o(r: Option<decimal>) -> text {
    match r {
      Some(v) => Lab.f(v),
      None => "none|",
    }
  }

  fn bools() -> text {
    Lab.t(TextOps.parse_bool("true")) + Lab.t(TextOps.parse_bool("FALSE")) + Lab.t(TextOps.parse_bool("1")) + Lab.t(TextOps.parse_bool(" true"))
  }

  fn decs() -> text {
    Lab.d(NumOps.sum_decimal([1.10, 2.25, -0.35])) + Lab.d(NumOps.sum_decimal([])) + Lab.o(NumOps.min_decimal([2.5, 0.75, 1.0])) + Lab.o(NumOps.max_decimal([2.5, 10.0, 1.0])) + Lab.o(NumOps.min_decimal([]))
  }

  fn main() needs Console {
    print(Lab.bools())
    print(Lab.decs())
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
    let dir = std::env::temp_dir().join("nerva-std-batch19");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(out, "yes|no|err:`1` is not true or false|err:` true` is not true or false|\n3.00|0.00|0.75|10.00|none|\n", "{out}");
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}
