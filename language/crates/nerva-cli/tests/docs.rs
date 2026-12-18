//! `nerva docs` (RFC-017): the command, its size budget, and the no-drift checks on `docs/agent/*.md`.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_nerva");
const DOCS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/agent");
const TOPICS: [&str; 9] = ["syntax", "std", "types", "effects", "layers", "tests", "errors", "commands", "blueprints"];
/// Bytes of printed output (about 4 characters per token). Raising one is a deliberate edit reviewed with RFC-017.
const CORE_BUDGET: usize = 16_000;
const TOPIC_BUDGET: usize = 24_000;

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

fn stdout(args: &[&str]) -> String {
    let out = run(args);
    assert!(out.status.success(), "nerva {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nerva-docs-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn version() -> String {
    stdout(&["--version"]).trim().strip_prefix("nerva ").unwrap().to_string()
}

fn md_files() -> Vec<(String, String)> {
    let mut files: Vec<_> = std::fs::read_dir(DOCS).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
    files.sort();
    files.iter().map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(p).unwrap())).collect()
}

#[test]
fn core_first_line_has_version() {
    let text = stdout(&["docs"]);
    assert_eq!(text.lines().next().unwrap(), format!("# Nerva {} agent docs", version()));
    assert!(text.contains("nerva docs --list"), "core must point at the topic list");
}

#[test]
fn list_names_every_topic() {
    let text = stdout(&["docs", "--list"]);
    let names: Vec<&str> = text.lines().map(|l| l.split_whitespace().next().unwrap()).collect();
    assert_eq!(names.len(), 11, "{text}");
    for want in std::iter::once("core").chain(TOPICS).chain(["all"]) {
        assert!(names.contains(&want), "missing {want} in\n{text}");
    }
}

#[test]
fn each_topic_prints_its_file() {
    for t in TOPICS {
        // `std` prints an index; its full text is `std all` (below)
        let text = if t == "std" { stdout(&["docs", "std", "all"]) } else { stdout(&["docs", t]) };
        let file = std::fs::read_to_string(format!("{DOCS}/{t}.md")).unwrap();
        assert_eq!(text, file, "topic {t} must print docs/agent/{t}.md unchanged");
        assert!(text.starts_with("# "), "topic {t} must start with a title");
    }
}

#[test]
fn all_prints_every_page() {
    let text = stdout(&["docs", "all"]);
    assert!(text.starts_with(&stdout(&["docs"])), "all must start with core");
    for t in TOPICS {
        let page = if t == "std" { stdout(&["docs", "std", "all"]) } else { stdout(&["docs", t]) };
        assert!(text.contains(&page), "all is missing topic {t}");
    }
}

#[test]
fn unknown_topic_exits_1() {
    let out = run(&["docs", "nope"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("no topic named `nope`") && err.contains("topics:"), "{err}");
    assert!(out.stdout.is_empty());
}

#[test]
fn bad_usage_exits_2() {
    for args in [&["docs", "core", "types"][..], &["docs", "--nope"]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: nerva docs [<topic>|--list]"));
    }
}

#[test]
fn works_without_a_project() {
    let dir = tmp("empty");
    let out = Command::new(BIN).arg("docs").current_dir(&dir).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("# Nerva "));
    // `--format=json` is accepted and ignored: the docs are prose
    assert_eq!(stdout(&["docs", "--format=json"]), stdout(&["docs"]));
}

#[test]
fn core_within_budget() {
    let n = stdout(&["docs"]).len();
    assert!(n <= CORE_BUDGET, "core is {n} bytes, budget {CORE_BUDGET}");
}

#[test]
fn topics_within_budget() {
    for t in TOPICS {
        let n = stdout(&["docs", t]).len();
        assert!(n <= TOPIC_BUDGET, "topic {t} is {n} bytes, budget {TOPIC_BUDGET}");
    }
}

/// The ` ```nrv <path> ` blocks of one Markdown file as (path, source). Panics on a path-less or duplicate block.
fn nrv_blocks(name: &str, text: &str) -> Vec<(String, String)> {
    let mut blocks: Vec<(String, String)> = vec![];
    let mut open: Option<(String, String)> = None;
    for line in text.lines() {
        if let Some((_, body)) = open.as_mut() {
            if line.starts_with("```") {
                blocks.push(open.take().unwrap());
            } else {
                body.push_str(line);
                body.push('\n');
            }
        } else if let Some(info) = line.strip_prefix("```nrv").or_else(|| line.strip_prefix("```toml").filter(|i| i.starts_with(' '))) {
            let path = info.trim();
            assert!(info.starts_with(' ') && !path.is_empty(), "{name}.md: an nrv fence needs a path (```nrv main.nrv), found `{line}`");
            assert!(!blocks.iter().any(|b| b.0 == path), "{name}.md: duplicate nrv path {path}");
            open = Some((path.to_string(), String::new()));
        }
    }
    assert!(open.is_none(), "{name}.md: unclosed fence");
    blocks
}

#[test]
fn examples_check_and_test() {
    let mut checked = 0;
    for (name, text) in md_files() {
        let blocks = nrv_blocks(&name, &text);
        if blocks.is_empty() {
            continue;
        }
        let dir = tmp(&name);
        for (path, src) in &blocks {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, src).unwrap();
        }
        let d = dir.to_str().unwrap();
        let check = run(&["check", "--read-only", d]);
        assert!(check.status.success(), "{name}.md: nerva check failed:\n{}{}", String::from_utf8_lossy(&check.stdout), String::from_utf8_lossy(&check.stderr));
        if dir.join("tests").is_dir() {
            let test = run(&["test", d]);
            assert!(test.status.success(), "{name}.md: nerva test failed:\n{}{}", String::from_utf8_lossy(&test.stdout), String::from_utf8_lossy(&test.stderr));
        }
        checked += 1;
    }
    assert!(checked >= 5, "expected examples in at least 5 doc files, found {checked}");
}

fn rust_sources(dir: &Path, out: &mut String) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push_str(&std::fs::read_to_string(p).unwrap());
        }
    }
}

#[test]
fn error_codes_exist() {
    let mut src = String::new();
    for krate in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap().flatten() {
        if krate.path().join("src").is_dir() {
            rust_sources(&krate.path().join("src"), &mut src);
        }
    }
    let mut seen = 0;
    for (name, text) in md_files() {
        let b = text.as_bytes();
        for i in 0..b.len().saturating_sub(4) {
            let boundary = i == 0 || !b[i - 1].is_ascii_alphanumeric();
            if b[i] == b'E' && boundary && b[i + 1..i + 5].iter().all(u8::is_ascii_digit) {
                let code = &text[i..i + 5];
                assert!(src.contains(&format!("\"{code}\"")), "{name}.md names {code}, which no compiler source defines");
                seen += 1;
            }
        }
    }
    assert!(seen > 20, "the error scan found only {seen} codes");
}

#[test]
fn flags_in_usage() {
    let usage = String::from_utf8(run(&[]).stderr).unwrap();
    assert!(usage.contains("nerva docs"), "{usage}");
    for (name, text) in md_files() {
        let b = text.as_bytes();
        for i in 0..b.len().saturating_sub(3) {
            if &b[i..i + 2] == b"--" && (i == 0 || b[i - 1] != b'-') && b[i + 2].is_ascii_lowercase() {
                let len = b[i + 2..].iter().take_while(|c| c.is_ascii_lowercase() || **c == b'-').count();
                let flag = &text[i..i + 2 + len];
                assert!(usage.contains(flag), "{name}.md names {flag}, which the usage line does not list");
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn launcher_selects_version() {
    let home = tmp("home");
    let cwd = tmp("cwd");
    let dir = home.join("toolchains/9.9.9");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(BIN, dir.join("nerva")).unwrap();
    let launch = |v: &str| {
        Command::new(BIN).args([v, "docs"]).current_dir(&cwd).env("NERVA_HOME", &home).env("CI", "true").env_remove("NERVA_TOOLCHAIN").env_remove("NERVA_TOOLCHAIN_ACTIVE").env_remove("NERVA_TOOLCHAIN_REGISTRY").output().unwrap()
    };
    let out = launch("+9.9.9");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).lines().next().unwrap(), format!("# Nerva {} agent docs", version()));
    // a version that is not installed is a launcher error, so `+version docs` really is routed by version
    let missing = launch("+9.9.8");
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("9.9.8"));
}

mod common;

/// A library an agent cannot find in `nerva docs` does not exist for it: every operation of every standard contract is named in some page.
#[test]
fn every_std_operation_is_documented() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let pages: String = std::fs::read_dir(root.join("../../../docs/agent")).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap_or_default()).collect();
    let mut missing = vec![];
    for entry in std::fs::read_dir(root.join("std")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "nrv") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        let mut contract = String::new();
        for line in src.lines() {
            if let Some(name) = line.strip_prefix("contract ") {
                contract = name.split_whitespace().next().unwrap_or("").to_string();
            } else if let Some(op) = line.trim_start().strip_prefix("fn ").filter(|_| !contract.is_empty()) {
                let op = op.split('(').next().unwrap_or("");
                if !pages.contains(&format!("{contract}.{op}")) && !pages.contains(&format!("`{op}`")) && !pages.contains(&format!("`{op}(")) {
                    missing.push(format!("{contract}.{op}"));
                }
            }
        }
    }
    assert!(missing.is_empty(), "documented nowhere in docs/agent: {missing:?}");
}

/// `nerva docs std` is an index an agent reads in one go; one library's details are one more call away.
#[test]
fn std_is_an_index_with_a_page_per_library() {
    let index = stdout(&["docs", "std"]);
    let full = stdout(&["docs", "std", "all"]);
    assert!(index.len() * 3 < full.len(), "the index ({} bytes) must be far smaller than the full text ({})", index.len(), full.len());
    for want in ["`import std.json`: `Json`", "`import std.list`: `ListOps`: get_or", "try_fold", "`import std.log`: `LogOps`", "nerva docs std json"] {
        assert!(index.contains(want), "missing `{want}` in\n{index}");
    }
    let json = stdout(&["docs", "std", "json"]);
    assert!(json.contains("Json.encode") && !json.contains("ListOps.get_or"), "{json}");
    let list = stdout(&["docs", "std", "list"]);
    assert!(list.contains("ListOps.try_fold") && !list.contains("Json.encode"), "{list}");
    let out = run(&["docs", "std", "nope"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("modules:"));
}
