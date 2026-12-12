use std::process::Command;

const NERVA: &str = env!("CARGO_BIN_EXE_nerva");

/// `nerva run` and a built binary print the same origin trail for an `Err` that `main` returns.
#[test]
fn main_error_prints_its_origin_trail_when_run_and_when_built() {
    let dir = std::env::temp_dir().join(format!("nerva-error-origin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = "class Main {\n  fn leaf(n: integer) -> Result<integer, text> { Err(\"bad input\") }\n\n  fn mid(n: integer) -> Result<integer, text> {\n    let v = Main.leaf(n)?\n    Ok(v + 1)\n  }\n\n  fn main() -> Result<integer, text> {\n    let v = Main.mid(1)?\n    Ok(v)\n  }\n}\n";
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    let bin = dir.join("prog");
    let built = Command::new(NERVA).arg("build").arg(&dir).arg(format!("--out={}", bin.display())).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let outs = [Command::new(NERVA).arg("run").arg(&dir).output().unwrap(), Command::new(&bin).output().unwrap()];
    let errs: Vec<String> = outs
        .iter()
        .map(|o| {
            assert_eq!(o.status.code(), Some(1));
            String::from_utf8_lossy(&o.stderr).into_owned()
        })
        .collect();
    assert!(errs[0].contains("runtime error: main returned an error: Str(\"bad input\")"), "{}", errs[0]);
    assert!(errs[0].contains("created at main.nrv:2:") && errs[0].contains("in Main.leaf"), "{}", errs[0]);
    assert_eq!(errs[0].matches("propagated by ? in").count(), 2, "{}", errs[0]);
    assert_eq!(errs[0], errs[1]);
}

/// The trail is out of band: `==` and `show` on an `Err` are unchanged, and `Err(e) => Err(e)` starts a new trail.
#[test]
fn trail_does_not_change_values_and_a_rewrap_starts_a_new_trail() {
    let dir = std::env::temp_dir().join(format!("nerva-error-origin-edge-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    let src = "class Main {\n  fn leaf() -> Result<integer, text> { Err(\"bad\") }\n\n  fn wrap() -> Result<integer, text> {\n    match Main.leaf() {\n      Ok(v) => Ok(v),\n      Err(e) => Err(e),\n    }\n  }\n}\n";
    let tests = "import main\n\ntest for Main {\n  test fn wrap \"Equality ignores the trail\" {\n    assert Main.wrap() == Err(\"bad\")\n    assert Main.leaf() == Main.wrap()\n  }\n\n  test fn wrap \"A rewrap starts a new trail\" {\n    assert Main.wrap() == Ok(1)\n  }\n}\n";
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), tests).unwrap();
    let out = Command::new(NERVA).arg("test").arg(&dir).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("PASS tests/main.nrvt::Equality ignores the trail"), "{text}");
    assert!(text.contains("FAIL tests/main.nrvt::A rewrap starts a new trail"), "{text}");
    assert!(text.contains("left : Main.wrap() = Err(\"bad\")"), "{text}");
    assert_eq!(text.matches("created at main.nrv:7:").count(), 1, "{text}");
    assert_eq!(text.matches("propagated by ?").count(), 0, "{text}");
}

/// Runs `nerva test` on a scratch project and returns its stdout and stderr together.
fn test_output(name: &str, src: &str, tests: &str) -> String {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("main.nrv"), src).unwrap();
    std::fs::write(dir.join("tests/main.nrvt"), tests).unwrap();
    let out = Command::new(NERVA).arg("test").arg(&dir).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}

const TWO_ERRORS: &str = "class Main {\n  fn first() -> Result<integer, text> { Err(\"bad\") }\n\n  fn second() -> Result<integer, text> { Err(\"bad\") }\n\n  fn other() -> Result<integer, text> { Err(\"worse\") }\n}\n";

/// KNOWN LIMITATION, pinned (RFC-026, RFC-027): the origin trail is one global slot matched by payload
/// equality, so two equal `Err` payloads cannot be told apart. The failing value below came from `first`, but
/// the trail names `second`, the later origin. Fixing it would mean tagging values, which would change equality
/// or the `Value` shape for a debugging aid.
#[test]
fn equal_payloads_from_different_functions_report_the_later_origin() {
    let tests = "import main\n\ntest for Main {\n  test \"Equal payloads share one trail\" {\n    let a = Main.first()\n    let b = Main.second()\n    assert a == Ok(1)\n  }\n}\n";
    let text = test_output("nerva-origin-equal", TWO_ERRORS, tests);
    assert!(text.contains("FAIL tests/main.nrvt::Equal payloads share one trail"), "{text}");
    assert_eq!(text.matches("created at main.nrv:4:").count(), 1, "the later origin (second) is reported: {text}");
    assert_eq!(text.matches("created at main.nrv:2:").count(), 0, "the real origin (first) is not: {text}");
}

/// A different payload does not match the slot: the earlier error gets no trail at all.
#[test]
fn a_different_payload_after_the_error_gets_no_trail() {
    let tests = "import main\n\ntest for Main {\n  test \"Different payloads lose the trail\" {\n    let a = Main.first()\n    let b = Main.other()\n    assert a == Ok(1)\n  }\n}\n";
    let text = test_output("nerva-origin-different", TWO_ERRORS, tests);
    assert!(text.contains("FAIL tests/main.nrvt::Different payloads lose the trail"), "{text}");
    assert_eq!(text.matches("created at").count(), 0, "{text}");
}
