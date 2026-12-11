//! RFC-035 phase 3: inheritance behaves the same under `nerva run` and a built binary, and `rename` follows override families.
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

const COUNTER: &str = r#"class Counter {
  field step: integer
  field total: integer

  fn add(self, n: integer) -> Counter { Counter(self.step, self.total + n * self.step) }
  fn value(self) -> integer { self.total }
}
"#;

const DOUBLER: &str = r#"import counter

class Doubler extends Counter {
  override fn add(self, n: integer) -> Counter { Counter.add(self, n * 2) }
}
"#;

const MAIN: &str = r#"import counter
import doubler

class Main {
  fn main() -> Result<unit, text> needs Console {
    let c = Doubler(1, 0)
    print(to_text(c.add(3).value()))
    print(to_text(Counter.add(c, 3).value()))
    print(to_text(Doubler.value(c)))
    Ok(())
  }
}
"#;

fn nerva(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

fn sample(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-inherit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("counter.nrv"), COUNTER).unwrap();
    std::fs::write(d.join("doubler.nrv"), DOUBLER).unwrap();
    std::fs::write(d.join("main.nrv"), MAIN).unwrap();
    d
}

#[test]
fn dispatch_is_the_same_interpreted_and_built() {
    let d = sample("run");
    let p = d.to_str().unwrap();
    let check = nerva(&["check", p]);
    assert!(check.status.success(), "{}{}", String::from_utf8_lossy(&check.stdout), String::from_utf8_lossy(&check.stderr));
    let run = nerva(&["run", p]);
    let out = d.join("app");
    assert!(nerva(&["build", p, &format!("--out={}", out.display())]).status.success());
    let built = Command::new(&out).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "6\n3\n0\n", "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(run.stdout, built.stdout);
}

#[test]
fn rename_follows_the_family_and_refuses_an_override() {
    let d = sample("rename");
    let p = d.to_str().unwrap();
    let refused = nerva(&["rename", p, "Doubler.add", "plus"]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E1105"), "{}", String::from_utf8_lossy(&refused.stderr));
    let ok = nerva(&["rename", p, "Counter.add", "plus"]);
    assert!(ok.status.success(), "{}{}", String::from_utf8_lossy(&ok.stdout), String::from_utf8_lossy(&ok.stderr));
    assert!(std::fs::read_to_string(d.join("doubler.nrv")).unwrap().contains("override fn plus("));
    let run = nerva(&["run", p]);
    assert_eq!(String::from_utf8_lossy(&run.stdout), "6\n3\n0\n");
}
