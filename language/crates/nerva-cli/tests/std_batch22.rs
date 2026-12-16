//! RFC-043 batch 22: decimals in JSON keep every digit (no `f64`). Hand-written expectations.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json

type Line { amount: decimal, qty: integer }

class Lab {
  fn r(x: Result<Line, text>) -> text {
    match x {
      Ok(l) => Json.encode(l) + "|",
      Err(e) => "err:" + e + "|",
    }
  }

  fn at(x: Result<Option<decimal>, text>) -> text {
    match x {
      Ok(Some(d)) => Json.encode(d) + "|",
      Ok(None) => "none|",
      Err(e) => "err:" + e + "|",
    }
  }

  fn main() needs Console {
    print(Lab.r(Json.decode("{\"amount\":12345678901234567.89,\"qty\":9223372036854775807}", Line)))
    print(Lab.r(Json.decode("{\"amount\":0.1000000000000000055511151231257827,\"qty\":1}", Line)))
    print(Lab.r(Json.decode("{\"amount\":\"19.99\",\"qty\":2}", Line)))
    print(Lab.r(Json.decode("{\"amount\":1.5e2,\"qty\":2}", Line)))
    print(Lab.r(Json.decode("{\"amount\":2,\"qty\":2.0}", Line)))
    print(Lab.at(Json.decimal_at("{\"a\":[1,{\"b\":99999999999999999.999}]}", "$.a[1].b")))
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
    let dir = std::env::temp_dir().join("nerva-std-batch22");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    let out = run(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        "{\"amount\":12345678901234567.89,\"qty\":9223372036854775807}|",
        "{\"amount\":0.1000000000000000055511151231257827,\"qty\":1}|",
        "{\"amount\":19.99,\"qty\":2}|",
        "err:$.amount: expected decimal, found number|",
        "err:$.qty: expected integer, found number|",
        "99999999999999999.999|",
    ];
    for (got, w) in out.lines().zip(want) {
        assert_eq!(got, w, "{out}");
    }
    let bin = dir.join("app");
    run(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(run(&mut Command::new(Path::new(&bin))), out);
    let _ = std::fs::remove_dir_all(&dir);
}
