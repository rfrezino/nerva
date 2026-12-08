//! `examples/coreutils`: checks and tests clean, and every case behaves the same under `nerva run` and in a
//! built binary (RFC-000 decision 27).
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

const NERVA: &str = env!("CARGO_BIN_EXE_nerva");

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/coreutils")
}

fn nerva(cmd: &str) -> std::process::Output {
    Command::new(NERVA).args([cmd, "--format=json"]).arg(project()).output().unwrap()
}

#[test]
fn checks_and_tests_pass_without_warnings() {
    for cmd in ["check", "test"] {
        let out = nerva(cmd);
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(out.status.success(), "{cmd}: {json}");
        assert_eq!(json["diagnostics"], serde_json::json!([]), "{cmd}");
    }
    let json: serde_json::Value = serde_json::from_slice(&nerva("test").stdout).unwrap();
    let results = json["result"].as_array().unwrap();
    assert!(results.len() > 100 && results.iter().all(|r| r["status"] == "pass"), "{json}");
}

fn binary() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let out = std::env::temp_dir().join(format!("nerva-coreutils-bin-{}", std::process::id()));
        let b = Command::new(NERVA).arg("build").arg(project()).arg(format!("--out={}", out.display())).output().unwrap();
        assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));
        out
    })
}

/// (stdout, stderr, exit code) of one run, `via_binary` or through `nerva run`.
fn exec(via_binary: bool, args: &[&str], stdin: &str, cwd: &Path) -> (String, String, i32) {
    let mut c = if via_binary {
        Command::new(binary())
    } else {
        let mut c = Command::new(NERVA);
        c.arg("run").arg(project()).arg("--");
        c
    };
    let mut child = c.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap())
}

/// A case: arguments, stdin, expected stdout and exit code.
const CASES: &[(&[&str], &str, &str, i32)] = &[
    (&["echo", "hi", "there"], "", "hi there\n", 0),
    (&["echo", "-n", "a"], "", "a", 0),
    (&["echo", "-e", "a\\tb\\n"], "", "a\tb\n\n", 0),
    (&["seq", "3"], "", "1\n2\n3\n", 0),
    (&["seq", "-s,", "2", "2", "9"], "", "2,4,6,8\n", 0),
    (&["sort"], "b\na\nb\n", "a\nb\nb\n", 0),
    (&["sort", "-nr"], "3\n10\n2\n", "10\n3\n2\n", 0),
    (&["uniq", "-c"], "a\na\nb\n", "      2 a\n      1 b\n", 0),
    (&["wc", "-l"], "x\ny\nz\n", "3\n", 0),
    (&["wc"], "a b\n", "      1       2       4\n", 0),
    (&["head", "-n", "2"], "1\n2\n3\n", "1\n2\n", 0),
    (&["tail", "-n", "1"], "1\n2\n3\n", "3\n", 0),
    (&["tac"], "1\n2\n", "2\n1\n", 0),
    (&["cut", "-d,", "-f2"], "a,b,c\nd,e,f\n", "b\ne\n", 0),
    (&["tr", "a-z", "A-Z"], "hello\n", "HELLO\n", 0),
    (&["tr", "-d", "l"], "hello\n", "heo\n", 0),
    (&["nl"], "a\n\nb\n", "     1\ta\n       \n     2\tb\n", 0),
    (&["paste", "-s", "-d,", "-"], "a\nb\nc\n", "a,b,c\n", 0),
    (&["cat", "-n"], "a\nb\n", "     1\ta\n     2\tb\n", 0),
    (&["basename", "/a/b.txt", ".txt"], "", "b\n", 0),
    (&["dirname", "/a/b.txt"], "", "/a\n", 0),
    (&["test", "3", "-lt", "5"], "", "", 0),
    (&["test", "-f", "/nonexistent"], "", "", 1),
    (&["false"], "", "", 1),
    (&["true"], "", "", 0),
    (&["nope"], "", "", 1),
    (&["cat", "/nonexistent"], "", "", 1),
];

#[test]
fn utilities_behave_the_same_in_run_and_in_a_binary() {
    let here = std::env::temp_dir();
    for (args, stdin, want_out, want_code) in CASES {
        let run = exec(false, args, stdin, &here);
        let bin = exec(true, args, stdin, &here);
        assert_eq!(run, bin, "run and binary differ for {args:?}");
        assert_eq!((run.0.as_str(), run.2), (*want_out, *want_code), "{args:?}: stderr {:?}", run.1);
    }
}

#[test]
fn errors_go_to_stderr() {
    let here = std::env::temp_dir();
    let (out, err, code) = exec(true, &["cat", "/nonexistent"], "", &here);
    assert_eq!((out.as_str(), err.as_str(), code), ("", "cat: /nonexistent: No such file or directory\n", 1));
    let (_, err, code) = exec(true, &["nope"], "", &here);
    assert_eq!((err.as_str(), code), ("coreutils: unknown utility 'nope'\n", 1));
}

#[test]
fn a_filesystem_session_gives_the_same_result_in_both_modes() {
    let script: &[&[&str]] = &[
        &["mkdir", "-p", "d/sub"],
        &["touch", "d/a", "d/sub/b"],
        &["cp", "d/a", "d/c"],
        &["cp", "-r", "d", "e"],
        &["mv", "e", "f"],
        &["ls", "-a", "f"],
        &["ls", "f/sub"],
        &["rm", "d/sub"],
        &["rm", "-r", "f"],
        &["rm", "-rf", "d/sub", "d/c"],
        &["ls", "d"],
        &["test", "-d", "d"],
        &["test", "-d", "f"],
        &["rmdir", "d"],
        &["unlink", "d/a"],
        &["rmdir", "d"],
        &["ls", "d"],
    ];
    let mut transcripts = vec![];
    for via_binary in [false, true] {
        let dir = std::env::temp_dir().join(format!("nerva-cu-session-{}-{via_binary}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let t: Vec<(String, String, i32)> = script.iter().map(|a| exec(via_binary, a, "", &dir)).collect();
        let _ = std::fs::remove_dir_all(&dir);
        transcripts.push(t);
    }
    assert_eq!(transcripts[0], transcripts[1]);
    let codes: Vec<i32> = transcripts[0].iter().map(|t| t.2).collect();
    assert_eq!(codes, [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 2]);
    assert_eq!(transcripts[0][5].0, ".\n..\na\nc\nsub\n");
}

#[test]
fn loops_over_a_large_input_do_not_overflow_the_stack() {
    let here = std::env::temp_dir();
    let input: String = (0..50_000).map(|i| format!("line {i}\n")).collect();
    for args in [&["uniq", "-c"][..], &["nl", "-b", "t"], &["cat", "-n"], &["wc", "-l"], &["paste", "-s", "-d,", "-"]] {
        let run = exec(false, args, &input, &here);
        let bin = exec(true, args, &input, &here);
        assert_eq!(run, bin, "run and binary differ for {args:?}");
        assert!(!run.1.contains("stack overflow") && run.2 == 0, "{args:?}: {}", run.1.chars().take(200).collect::<String>());
    }
}
