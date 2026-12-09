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
    (&["fold", "-w", "4"], "abcdefghij\n", "abcd\nefgh\nij\n", 0),
    (&["fold", "-s", "-w", "8"], "hello world foo\n", "hello \nworld \nfoo\n", 0),
    (&["expand", "-t", "4"], "a\tb\n", "a   b\n", 0),
    (&["expand", "-i"], "\tx\ty\n", "        x\ty\n", 0),
    (&["unexpand", "-a"], "        x       y\n", "\tx\ty\n", 0),
    (&["unexpand"], "        x\n", "\tx\n", 0),
    (&["comm", "-", "/nonexistent"], "a\n", "", 1),
    (&["tsort"], "a b\nb c\n", "a\nb\nc\n", 0),
    (&["tsort"], "a b\nb a\n", "a\nb\n", 1),
    (&["factor"], "360\n97\n", "360: 2 2 2 3 3 5\n97: 97\n", 0),
    (&["factor", "x"], "", "", 1),
    (&["pathchk", "-p", "a*b"], "", "", 1),
    (&["pathchk", "a/b"], "", "", 0),
    (&["expr", "2", "+", "3", "*", "4"], "", "14\n", 0),
    (&["expr", "length", "hello"], "", "5\n", 0),
    (&["expr", "1", "-", "1"], "", "0\n", 1),
    (&["expr", "1", "/", "0"], "", "", 3),
    (&["expr", "a", ":", "b"], "", "", 2),
    (&["shuf"], "only\n", "only\n", 0),
    (&["shuf", "-e", "x"], "", "x\n", 0),
    (&["shuf", "-r", "-n", "2", "-e", "z"], "", "z\nz\n", 0),
    (&["join", "-", "/nonexistent"], "1 a\n", "", 1),
    (&["ln", "-s", "a", "b"], "", "", 1),
    (&["split", "-b", "1"], "x\n", "", 1),
    (&["mktemp", "/tmp/XX"], "", "", 1),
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

#[test]
fn comm_reads_two_files() {
    let dir = std::env::temp_dir().join(format!("nerva-cu-comm-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a"), "a\nb\nc\n").unwrap();
    std::fs::write(dir.join("b"), "b\nc\nd\n").unwrap();
    for args in [&["comm", "a", "b"][..], &["comm", "-12", "a", "b"], &["comm", "-3", "a", "b"]] {
        let (run, bin) = (exec(false, args, "", &dir), exec(true, args, "", &dir));
        assert_eq!(run, bin, "{args:?}");
    }
    assert_eq!(exec(true, &["comm", "a", "b"], "", &dir).0, "a\n\t\tb\n\t\tc\n\td\n");
    assert_eq!(exec(true, &["comm", "-12", "a", "b"], "", &dir).0, "b\nc\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tools that touch files, run in a scratch directory through both modes.
#[test]
fn file_tools_behave_the_same_in_both_modes() {
    let outputs: Vec<_> = [false, true]
        .map(|via_binary| {
            let dir = std::env::temp_dir().join(format!("nerva-cu-tools-{}-{via_binary}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("a"), "1 a\n2 b\n3 c\n").unwrap();
            std::fs::write(dir.join("b"), "1 x\n3 y\n").unwrap();
            let mut t = vec![];
            for args in [
                &["join", "a", "b"][..],
                &["join", "-a", "1", "-e", "?", "-o", "0,2.2", "a", "b"],
                &["join", "-v", "1", "a", "b"],
                &["split", "-l", "2", "a", "piece"],
                &["ln", "a", "hard"],
                &["ln", "-v", "a", "hard2"],
                &["ln", "a", "hard"],
                &["shuf", "-i", "4-4"],
                &["mktemp", "t.XXXXXX"],
                &["mktemp", "-d", "--suffix=.d", "dir.XXXX"],
                &["mktemp", "-u", "u.XXXXXX"],
            ] {
                t.push(exec(via_binary, args, "", &dir));
            }
            let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            let content = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
            assert_eq!((content("pieceaa"), content("pieceab"), content("hard")), ("1 a\n2 b\n".into(), "3 c\n".into(), "1 a\n2 b\n3 c\n".into()));
            assert!(names.iter().all(|n| !n.starts_with("u.")), "-u must not create anything");
            let _ = std::fs::remove_dir_all(&dir);
            (t, names.len(), t_names(&names))
        })
        .into();
    assert_eq!(outputs[0].0[0].0, "1 a x\n3 c y\n");
    assert_eq!(outputs[0].0[1].0, "1 x\n2 ?\n3 y\n");
    assert_eq!(outputs[0].0[2].0, "2 b\n");
    assert_eq!(outputs[0].0[7].0, "4\n");
    let codes: Vec<i32> = outputs[0].0.iter().map(|t| t.2).collect();
    assert_eq!(codes, [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
    assert!(outputs[0].1 == outputs[1].1 && outputs[0].2 == outputs[1].2, "different files: {:?} {:?}", outputs[0].2, outputs[1].2);
}

/// File names with the random part blanked, so run and binary can be compared.
fn t_names(names: &[String]) -> Vec<String> {
    names.iter().map(|n| if n.starts_with("t.") || n.starts_with("dir.") { format!("{}*", &n[..n.find('.').unwrap()]) } else { n.clone() }).collect()
}

/// The coverage table in the README lists all 108 reference utilities, and the ones it calls done are exactly
/// the ones the multicall program lists.
#[test]
fn readme_coverage_table_matches_the_registry() {
    let readme = std::fs::read_to_string(project().join("README.md")).unwrap();
    let rows: Vec<Vec<&str>> = readme
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| l.split('|').map(str::trim).collect())
        .filter(|c: &Vec<&str>| matches!(c.get(2), Some(&"done" | &"missing" | &"out of scope")))
        .collect();
    assert_eq!(rows.len(), 108);
    let done: Vec<&str> = rows.iter().filter(|c| c[2] == "done").map(|c| c[1].trim_matches('`')).collect();
    let (out, _, _) = exec(false, &[], "", &std::env::temp_dir());
    let listed: Vec<&str> = out.lines().skip(1).filter(|n| *n != "[").collect();
    assert_eq!(done, listed, "README done rows differ from Registry.all()");
    let counts = |s: &str| rows.iter().filter(|c| c[2] == s).count();
    let line = format!("**{} done, {} missing, {} out of scope**", counts("done"), counts("missing"), counts("out of scope"));
    assert!(readme.contains(&line), "README counts line should say {line}");
}
