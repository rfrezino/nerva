//! RFC-043 fifth batch: month arithmetic, `PathOps` parts, `TextOps` strip/count, base64url,
//! Euclidean division and `gcd`, `sha512`, `crc32`. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.text
import std.num
import std.datetime
import std.path
import std.encoding
import std.hash

class Lab {
  fn i(r: Result<integer, text>) -> text {
    match r {
      Ok(v) => "ok:" + to_text(v) + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn t(r: Result<text, text>) -> text {
    match r {
      Ok(v) => "ok:" + v + " ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn o(v: Option<text>) -> text {
    match v {
      Some(x) => "some:" + x + " ",
      None => "none ",
    }
  }

  fn b(v: bool) -> text { if v { "T" } else { "F" } }

  fn dates() -> text {
    Lab.b(DateTime.is_leap_year(2024)) + Lab.b(DateTime.is_leap_year(1900)) + " " + Lab.i(DateTime.days_in_month(2023, 2)) + Lab.i(DateTime.days_in_month(2024, 2)) + Lab.i(DateTime.days_in_month(2024, 13)) + Lab.t(DateTime.end_of_month("2024-02-10")) + Lab.t(DateTime.add_months("2024-01-31", 1)) + Lab.t(DateTime.add_months("2024-03-31", -1)) + Lab.t(DateTime.add_months("2023-11-15", 3)) + Lab.t(DateTime.add_months("2024-01-31", 12))
  }

  fn paths() -> text {
    "[" + PathOps.parent("a/b/c") + "][" + PathOps.parent("a") + "][" + PathOps.parent("/a") + "][" + PathOps.parent("/") + "][" + PathOps.parent("a/b/") + "][" + PathOps.file_name("a/b/c.txt") + "][" + PathOps.file_name("a/b/") + "] " + Lab.o(PathOps.extension("a/b.tar.gz")) + Lab.o(PathOps.extension(".bashrc")) + Lab.o(PathOps.extension("a.")) + Lab.o(PathOps.extension("x")) + "[" + PathOps.normalize("a//b/./c/../d") + "][" + PathOps.normalize("/../a") + "][" + PathOps.normalize("../a") + "][" + PathOps.normalize("a/..") + "]"
  }

  fn texts() -> text {
    Lab.o(TextOps.strip_prefix("foobar", "foo")) + Lab.o(TextOps.strip_suffix("foobar", "bar")) + Lab.o(TextOps.strip_prefix("foobar", "x")) + to_text(TextOps.count("banana", "an")) + to_text(TextOps.count("aaa", "aa")) + to_text(TextOps.count("a", "")) + " " + Lab.b(TextOps.is_blank("  \t")) + Lab.b(TextOps.is_blank("a ")) + Lab.b(TextOps.is_blank(""))
  }

  fn encodings() -> text {
    Encoding.base64url_encode("???>") + " " + Lab.t(Encoding.base64url_decode("Pz8_Pg")) + Lab.t(Encoding.base64url_decode("Pz8/Pg"))
  }

  fn nums() -> text {
    Lab.i(NumOps.div_euclid(-7, 2)) + Lab.i(NumOps.rem_euclid(-7, 2)) + Lab.i(NumOps.rem_euclid(7, -2)) + Lab.i(NumOps.div_euclid(1, 0)) + Lab.i(NumOps.gcd(12, 18)) + Lab.i(NumOps.gcd(0, 0)) + Lab.i(NumOps.gcd(-4, 6))
  }

  fn hashes() -> text {
    HashOps.sha512("abc") + " " + to_text(HashOps.crc32("123456789"))
  }

  fn main() needs Console {
    print(Lab.dates())
    print(Lab.paths())
    print(Lab.texts())
    print(Lab.encodings())
    print(Lab.nums())
    print(Lab.hashes())
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch5-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_and_build_agree() {
    let dir = project("run");
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    let want = [
        "TF ok:28 ok:29 err:invalid month 2024-13 ok:2024-02-29 ok:2024-02-29 ok:2024-02-29 ok:2024-02-15 ok:2025-01-31 ",
        "[a/b][][/][/][a][c.txt][b] some:gz none none none [a/b/d][/a][../a][.]",
        "some:bar some:foo none 210 TFT",
        "Pz8_Pg ok:???> err:base64url uses `-` and `_`, with no padding ",
        "ok:-4 ok:1 ok:1 err:division by zero ok:6 ok:0 ok:2 ",
        "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f 3421780262",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want);
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}
