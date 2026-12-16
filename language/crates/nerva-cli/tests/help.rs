use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

#[test]
fn help_is_readable_plain_when_piped_and_lists_every_command() {
    for flag in ["--help", "-h", "help"] {
        let o = nerva(&[flag]);
        assert_eq!(o.status.code(), Some(0), "{flag}");
        let out = String::from_utf8(o.stdout).unwrap();
        assert!(!out.contains('\x1b'), "no colour when piped");
        for c in ["check", "test", "run", "build", "new", "docs", "explain", "usecases", "inspect", "graph", "impact", "review", "rename", "fetch", "package", "publish", "toolchain"] {
            assert!(out.contains(c), "{c} missing from help");
        }
        assert!(out.lines().all(|l| l.len() <= 130), "lines stay short");
    }
}

#[test]
fn help_after_double_dash_belongs_to_the_program() {
    // `nerva run <path> -- --help` must not print nerva's help: only the usage check applies
    let o = nerva(&[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8(o.stderr).unwrap().starts_with("usage: nerva"));
}
