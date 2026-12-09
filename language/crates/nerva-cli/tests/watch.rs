use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const NERVA: &str = env!("CARGO_BIN_EXE_nerva");

/// Kills the child on every path, so a failed assertion cannot leave a watcher running.
struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn watch_streams_one_report_per_change() {
    let dir = std::env::temp_dir().join(format!("nerva-watch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.nrv");
    std::fs::write(&file, "class Main {\n  fn inc(n: integer) -> integer { n + 1 }\n}\n").unwrap();
    let mut child = Guard(Command::new(NERVA).args(["check", "--watch", "--format=json"]).arg(&dir).stdout(Stdio::piped()).spawn().unwrap());
    let (tx, rx) = mpsc::channel();
    let out = child.0.stdout.take().unwrap();
    std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|l| drop(tx.send(l))));
    let next = || -> serde_json::Value { serde_json::from_str(&rx.recv_timeout(Duration::from_secs(5)).expect("a report within 5 s")).unwrap() };
    let first = next();
    assert_eq!(first["diagnostics"], serde_json::json!([]));
    std::fs::write(&file, "class Main {\n  fn inc(n: integer) -> integer { n + \"x\" }\n}\n").unwrap();
    let second = next();
    assert!(second["diagnostics"].as_array().unwrap().iter().any(|d| d["severity"] == "error"), "{second}");
}

#[test]
fn watch_is_only_for_check() {
    let out = Command::new(NERVA).args(["test", "--watch", "."]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--watch is only supported by check"));
}

#[test]
fn watch_is_read_only() {
    let dir = std::env::temp_dir().join(format!("nerva-watch-ro-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.nrv");
    let messy = "class Main{fn   inc(n:integer)->integer{n+1}}";
    std::fs::write(&file, messy).unwrap();
    let mut child = Guard(Command::new(NERVA).args(["check", "--watch", "--format=json"]).arg(&dir).stdout(Stdio::piped()).spawn().unwrap());
    let out = child.0.stdout.take().unwrap();
    let first = BufReader::new(out).lines().next().unwrap().unwrap();
    assert!(first.contains("E0901"), "{first}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), messy);
}
