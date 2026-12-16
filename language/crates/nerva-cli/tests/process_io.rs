use std::io::Write;
use std::process::{Command, Stdio};

const MAIN: &str = r#"import std.text

class Main {
  fn main() -> integer needs Args, Console {
    let a = args()
    out(TextOps.join(a, "+"))
    err("warn")
    match read_stdin() {
      Ok(t) => out("|" + t),
      Err(e) => out(e),
    }
    count(a)
  }
}
"#;

fn project() -> tempdir::Dir {
    let d = tempdir::Dir::new();
    std::fs::write(d.0.join("main.nrv"), MAIN).unwrap();
    d
}

mod tempdir {
    pub struct Dir(pub std::path::PathBuf);
    impl Dir {
        pub fn new() -> Self {
            let p = std::env::temp_dir().join(format!("nerva-pio-{}-{:?}", "tmp", std::thread::current().id()).replace(['(', ')'], ""));
            std::fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn feed(mut c: Command, stdin: &str) -> std::process::Output {
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn check(o: std::process::Output) {
    assert_eq!(String::from_utf8_lossy(&o.stdout), "a+b|x\ny\n");
    assert_eq!(String::from_utf8_lossy(&o.stderr), "warn");
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn run_passes_args_stdin_streams_and_exit_status() {
    let d = project();
    let mut c = Command::new(env!("CARGO_BIN_EXE_nerva"));
    c.arg("run").arg(&d.0).args(["--", "a", "b"]);
    check(feed(c, "x\ny\n"));
}

#[test]
fn built_binary_behaves_the_same() {
    let d = project();
    let bin = d.0.join("prog.bin");
    let b = Command::new(env!("CARGO_BIN_EXE_nerva")).arg("build").arg(&d.0).arg(format!("--out={}", bin.display())).output().unwrap();
    assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));
    let mut c = Command::new(&bin);
    c.args(["a", "b"]);
    check(feed(c, "x\ny\n"));
}

#[test]
fn non_tail_recursion_is_deep_enough_for_a_loop_over_a_file_but_still_capped() {
    let d = tempdir::Dir::new();
    let src = |n: u32| {
        format!(
            "class Main {{\n  fn sum(i: integer, n: integer) -> integer {{\n    if i >= n {{\n      0\n    }} else {{\n      i + Main.sum(i + 1, n)\n    }}\n  }}\n\n  fn main() -> integer needs Console {{\n    out(to_text(Main.sum(0, {n})))\n    0\n  }}\n}}\n"
        )
    };
    let run = |n| {
        std::fs::write(d.0.join("main.nrv"), src(n)).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nerva")).arg("run").arg(&d.0).output().unwrap()
    };
    let ok = run(15000);
    assert_eq!(String::from_utf8_lossy(&ok.stdout), "112492500");
    let deep = run(30000);
    assert!(String::from_utf8_lossy(&deep.stderr).contains("stack overflow"));
}

mod common;
