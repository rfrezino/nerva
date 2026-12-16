//! RFC-043 sixth batch: `Url` parts, `TextOps.lines`/`words`, `NumOps` list ops, `FmtOps` bytes/ordinal/percent,
//! `DateTime` day of year, quarter and months between. Interpreter and built binary agree.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const MAIN: &str = r#"import std.json
import std.url
import std.text
import std.num
import std.fmt
import std.datetime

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

  fn p(r: Result<Option<integer>, text>) -> text {
    match r {
      Ok(Some(v)) => "port:" + to_text(v) + " ",
      Ok(None) => "port:none ",
      Err(e) => "err:" + e + " ",
    }
  }

  fn oi(o: Option<integer>) -> text {
    match o {
      Some(v) => "some:" + to_text(v) + " ",
      None => "none ",
    }
  }

  fn urls() -> text {
    let u = "HTTPS://User@Example.COM:8443/a/b?x=1#top"
    Lab.t(Url.scheme(u)) + Lab.t(Url.host(u)) + Lab.p(Url.port(u)) + Lab.t(Url.path(u)) + Lab.t(Url.query(u)) + Lab.t(Url.fragment(u)) + Lab.p(Url.port("http://h")) + Lab.t(Url.path("http://h")) + Lab.t(Url.host("/a"))
  }

  fn texts() -> text {
    Json.encode(TextOps.lines("a\r\nb\n")) + Json.encode(TextOps.words("  x  y\tz ")) + Json.encode(TextOps.lines(""))
  }

  fn nums() -> text {
    Lab.i(NumOps.sum([1, 2, 3])) + Lab.i(NumOps.sum([])) + Lab.i(NumOps.sum([9223372036854775807, 1])) + Lab.oi(NumOps.min_of([3, 1, 2])) + Lab.oi(NumOps.max_of([]))
  }

  fn fmts() -> text {
    FmtOps.bytes(1536) + " " + FmtOps.bytes(512) + " " + FmtOps.ordinal(22) + " " + FmtOps.ordinal(113) + " " + Lab.t(FmtOps.percent(1, 8, 1)) + Lab.t(FmtOps.percent(1, 0, 0)) + Lab.t(FmtOps.percent(1, 3, 7))
  }

  fn dates() -> text {
    Lab.i(DateTime.day_of_year("2024-03-01")) + Lab.i(DateTime.quarter("2024-05-10")) + Lab.t(DateTime.start_of_month("2024-05-10")) + Lab.i(DateTime.months_between("2024-01-31", "2024-02-29")) + Lab.i(DateTime.months_between("2024-01-31", "2024-03-31")) + Lab.i(DateTime.months_between("2024-03-31", "2024-01-01"))
  }

  fn main() needs Console {
    print(Lab.urls())
    print(Lab.texts())
    print(Lab.nums())
    print(Lab.fmts())
    print(Lab.dates())
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-std-batch6-{tag}"));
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
        "ok:https ok:example.com port:8443 ok:/a/b ok:x=1 ok:top port:none ok: err:`/a` is not a URL: expected scheme://host ",
        r#"["a","b"]["x","y","z"][]"#,
        "ok:6 ok:0 err:integer overflow some:1 none ",
        "1.5 KiB 512 B 22nd 113th ok:12.5% err:the whole is zero err:cannot show 7 places (0 to 6) ",
        "ok:61 ok:2 ok:2024-05-01 ok:0 ok:2 ok:-2 ",
    ]
    .join("\n")
        + "\n";
    assert_eq!(run, want);
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}
