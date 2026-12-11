//! `crc32` and the bit builtins give the same answers under `nerva run` and a built binary.
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nerva");

fn project(name: &str, body: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-crc-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.nrv"), format!("class Main {{\n  fn main() needs Console {{\n{body}\n  }}\n}}\n")).unwrap();
    dir
}

fn both(name: &str, body: &str) -> (std::process::Output, std::process::Output) {
    let dir = project(name, body);
    let ran = Command::new(BIN).arg("run").arg(&dir).output().unwrap();
    let bin = dir.join("app");
    assert!(Command::new(BIN).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap().status.success());
    let built = Command::new(&bin).output().unwrap();
    (ran, built)
}

#[test]
fn vectors_match_between_run_and_build() {
    let (ran, built) = both(
        "ok",
        "    print(to_text(crc32(\"123456789\")) + \" \" + to_text(crc32(\"\")) + \" \" + to_text(crc32(\"é\")))\n    print(to_text(bit_and(12, 10)) + \" \" + to_text(bit_or(12, 10)) + \" \" + to_text(bit_xor(12, 10)) + \" \" + to_text(shift_left(1, 40)) + \" \" + to_text(shift_right(-8, 1)))",
    );
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "3421780262 0 235179326\n8 14 6 1099511627776 -4\n", "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(ran.stdout, built.stdout);
}

#[test]
fn bad_shifts_fail_identically() {
    for (name, body, msg) in [("lost", "print(to_text(shift_left(3, 62)))", "integer overflow"), ("range", "print(to_text(shift_right(1, 63)))", "shift count out of range")] {
        let (ran, built) = both(name, &format!("    {body}"));
        assert!(!ran.status.success() && !built.status.success());
        assert!(String::from_utf8_lossy(&ran.stderr).contains(msg), "{}", String::from_utf8_lossy(&ran.stderr));
        assert_eq!(ran.stderr, built.stderr);
    }
}
