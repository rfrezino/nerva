//! Fieldless enums (RFC-036): interpreter and built binary agree, and `rename` reaches variants.
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const KIND: &str = r#"type Kind = Truncated | BadHeader | BadTerminator

type Damage { kind: Kind, at: integer }

class Classify {
  fn label(k: Kind) -> text {
    match k {
      Truncated => "truncated"
      BadHeader => "header"
      BadTerminator => "terminator"
    }
  }

  fn torn(k: Kind) -> bool {
    match k {
      Truncated => true
      _ => false
    }
  }

  fn fail(k: Kind) -> Result<integer, Damage> { Err(Damage(k, 3)) }

  fn through(k: Kind) -> Result<integer, Damage> {
    let n = Classify.fail(k)?
    Ok(n)
  }
}
"#;

const MAIN: &str = r#"import kind

class Main {
  fn show(r: Result<integer, Damage>) -> text {
    match r {
      Ok(n) => to_text(n)
      Err(d) => Classify.label(d.kind) + "@" + to_text(d.at)
    }
  }

  fn yes(b: bool) -> text { if b { "true" } else { "false" } }

  fn main() needs Console {
    print(Main.show(Classify.through(BadHeader)))
    print(Main.yes(Classify.torn(Truncated)))
    print(Main.yes(Truncated == Truncated))
    print(Main.yes(Truncated != BadTerminator))
  }
}
"#;

fn project(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-enum-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("kind.nrv"), KIND).unwrap();
    std::fs::write(dir.join("main.nrv"), MAIN).unwrap();
    dir
}

fn out(cmd: &mut Command) -> String {
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn built_binary_prints_what_run_prints() {
    let dir = project("build");
    let run = out(Command::new(BIN).arg("run").arg(&dir));
    assert_eq!(run, "header@3\ntrue\ntrue\ntrue\n");
    let bin = dir.join("app");
    out(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())));
    assert_eq!(out(&mut Command::new(Path::new(&bin))), run);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rename_changes_a_variant_at_every_use_and_pattern() {
    let dir = project("rename");
    out(Command::new(BIN).arg("rename").arg(&dir).arg("--symbol=BadHeader").arg("--to=BrokenHeader"));
    let kind = std::fs::read_to_string(dir.join("kind.nrv")).unwrap();
    let main = std::fs::read_to_string(dir.join("main.nrv")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(kind.contains("Truncated | BrokenHeader | BadTerminator") && kind.contains("BrokenHeader => \"header\""), "{kind}");
    assert!(main.contains("through(BrokenHeader)") && !main.contains("BadHeader"), "{main}");
}

#[test]
fn rename_refuses_a_lowercase_variant_name() {
    let dir = project("rename-bad");
    let o = Command::new(BIN).arg("rename").arg(&dir).arg("--symbol=BadHeader").arg("--to=brokenHeader").output().unwrap();
    let kind = std::fs::read_to_string(dir.join("kind.nrv")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!o.status.success());
    assert!(kind.contains("BadHeader"));
}
