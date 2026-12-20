//! Language-neutral compiler conformance runner. Any executable that speaks
//! `<compiler> <command> --format=json [args] <input-dir>` can be tested.
//! Diagnostics are compared by code + location only; messages are never compared.
//!
//! A `run` case runs the program in `input/` (`<compiler> run <input>`) and compares its standard output with
//! `expected/stdout` and its exit code with `expected/exit` (default 0). `run_parity` builds the same cases with
//! `build --transpile` and compares the native program with the same expectations.
//!
//! A case may hold `expected/files/`: a command that rewrites the project (`check` placing files, RFC-038 D8).
//! The runner then copies `input/` to a temp dir, runs the command there and compares the resulting file tree
//! (relative paths and contents, ignoring `.tmp-*` leftovers) with `expected/files/`. Cases without it run on
//! `input/` as before.
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Deserialize)]
struct Case {
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

pub struct Summary {
    pub total: usize,
    pub failed: Vec<String>,
}

fn find_cases(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.join("case.toml").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut es: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    es.sort();
    es.iter().for_each(|e| find_cases(e, out));
}

fn project(diags: &Value) -> Vec<String> {
    let mut v: Vec<String> = diags
        .as_array()
        .map(|a| a.iter().map(|d| format!("{} {}:{}:{}", d["code"].as_str().unwrap_or("?"), d["file"].as_str().unwrap_or("?"), d["line"], d["col"])).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &dest)?;
        } else {
            std::fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Every file under `dir` as (relative path, text), without temp leftovers.
fn file_tree(dir: &Path) -> std::collections::BTreeMap<String, String> {
    fn walk(base: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for p in rd.flatten().map(|e| e.path()) {
            if p.is_dir() {
                walk(base, &p, out);
            } else if !p.to_string_lossy().contains(".tmp-") {
                out.insert(p.strip_prefix(base).unwrap_or(&p).to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }
    let mut out = Default::default();
    walk(dir, dir, &mut out);
    out
}

fn spec(case: &Path) -> Result<Case, String> {
    toml::from_str(&std::fs::read_to_string(case.join("case.toml")).map_err(|e| e.to_string())?).map_err(|e| format!("case.toml: {e}"))
}

/// What a `run` case expects: standard output and exit code.
fn expected_run(case: &Path) -> (String, i32) {
    let out = std::fs::read_to_string(case.join("expected/stdout")).unwrap_or_default();
    let code = std::fs::read_to_string(case.join("expected/exit")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    (out, code)
}

fn same_run(what: &str, out: &std::process::Output, want: &(String, i32)) -> Result<(), String> {
    let got = (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.code().unwrap_or(-1));
    if &got == want { Ok(()) } else { Err(format!("{what} differs\n  expected: {want:?}\n  actual:   {got:?}")) }
}

fn run_case(compiler: &Path, case: &Path) -> Result<(), String> {
    let spec = spec(case)?;
    if spec.command == "run" {
        let out = Command::new(compiler).arg("run").arg(case.join("input")).args(&spec.args).output().map_err(|e| format!("cannot run compiler: {e}"))?;
        return same_run("output", &out, &expected_run(case));
    }
    let want_files = case.join("expected/files");
    let work = want_files.is_dir().then(|| std::env::temp_dir().join(format!("nerva-conf-run-{}-{}", std::process::id(), case.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()))));
    let dir = match &work {
        Some(w) => {
            let _ = std::fs::remove_dir_all(w);
            copy_tree(&case.join("input"), w).map_err(|e| format!("cannot copy input: {e}"))?;
            w.clone()
        }
        None => case.join("input"),
    };
    let out = Command::new(compiler).arg(&spec.command).arg("--format=json").args(&spec.args).arg(&dir).output().map_err(|e| format!("cannot run compiler: {e}"))?;
    let actual: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("compiler output is not JSON: {e}"))?;
    let read = |name: &str| -> Result<Option<Value>, String> {
        match std::fs::read_to_string(case.join("expected").join(name)) {
            Ok(s) => serde_json::from_str(&s).map(Some).map_err(|e| format!("{name}: {e}")),
            Err(_) => Ok(None),
        }
    };
    let want = project(&read("diagnostics.json")?.unwrap_or(Value::Array(vec![])));
    let got = project(&actual["diagnostics"]);
    if want != got {
        return Err(format!("diagnostics differ\n  expected: {want:?}\n  actual:   {got:?}"));
    }
    if let Some(r) = read("results.json")? {
        if r != actual["result"] {
            return Err(format!("result differs\n  expected: {r}\n  actual:   {}", actual["result"]));
        }
    }
    if let Some(w) = work {
        let (want, got) = (file_tree(&want_files), file_tree(&w));
        let _ = std::fs::remove_dir_all(&w);
        if want != got {
            let diff: Vec<String> = want.keys().chain(got.keys()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|k| want.get(*k) != got.get(*k)).cloned().collect();
            return Err(format!("files differ: {diff:?}"));
        }
    }
    Ok(())
}

/// The `run` cases through `build --transpile`: how many the Rust backend takes, which it does not support yet (with the
/// reason it gave), and which it builds but gets wrong (these must be none).
pub struct Parity {
    pub supported: usize,
    pub unsupported: Vec<String>,
    pub mismatched: Vec<String>,
}

pub fn run_parity(compiler: &Path, cases: &Path) -> Parity {
    let mut found = vec![];
    find_cases(cases, &mut found);
    let mut p = Parity { supported: 0, unsupported: vec![], mismatched: vec![] };
    let exe = std::env::temp_dir().join(format!("nerva-parity-{}", std::process::id()));
    for case in found.iter().filter(|c| spec(c).is_ok_and(|s| s.command == "run")) {
        let name = case.strip_prefix(cases).unwrap_or(case).display().to_string();
        let b = match Command::new(compiler).arg("build").arg(case.join("input")).arg("--transpile").arg(format!("--out={}", exe.display())).output() {
            Ok(b) => b,
            Err(e) => {
                p.mismatched.push(format!("{name}: cannot run compiler: {e}"));
                continue;
            }
        };
        match b.status.code() {
            Some(0) => {}
            Some(2) => {
                let err = String::from_utf8_lossy(&b.stderr);
                p.unsupported.push(format!("{name}: {}", err.lines().find(|l| l.contains("not supported")).unwrap_or("exit 2")));
                continue;
            }
            _ => {
                p.mismatched.push(format!("{name}: the build failed: {}", String::from_utf8_lossy(&b.stderr).lines().last().unwrap_or("")));
                continue;
            }
        }
        match Command::new(&exe).output() {
            Ok(out) => match same_run("native output", &out, &expected_run(case)) {
                Ok(()) => p.supported += 1,
                Err(e) => p.mismatched.push(format!("{name}: {e}")),
            },
            Err(e) => p.mismatched.push(format!("{name}: cannot run the native program: {e}")),
        }
    }
    let _ = std::fs::remove_file(&exe);
    p
}

pub fn run_suite(compiler: &Path, cases: &Path) -> Summary {
    let mut found = vec![];
    find_cases(cases, &mut found);
    let failed = found
        .iter()
        .filter_map(|c| run_case(compiler, c).err().map(|e| format!("{}: {e}", c.strip_prefix(cases).unwrap_or(c).display())))
        .collect();
    Summary { total: found.len(), failed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Removes the fixture folder when the test ends, even on a failed assert.
    struct Root(PathBuf);

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(name: &str, compiler_json: &str, expected_diag: Option<&str>) -> (PathBuf, PathBuf, Root) {
        let root = std::env::temp_dir().join(format!("nerva-conf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let case = root.join("cases/a/case1");
        std::fs::create_dir_all(case.join("input")).unwrap();
        std::fs::create_dir_all(case.join("expected")).unwrap();
        std::fs::write(case.join("case.toml"), "command = \"check\"\n").unwrap();
        if let Some(d) = expected_diag {
            std::fs::write(case.join("expected/diagnostics.json"), d).unwrap();
        }
        let bin = root.join("fake");
        std::fs::write(&bin, format!("#!/bin/sh\necho '{compiler_json}'\n")).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        (bin, root.join("cases"), Root(root))
    }

    #[test]
    fn a_case_with_expected_files_compares_the_tree_the_command_leaves() {
        // the fake compiler writes `out.txt` into the directory it is given (its last argument)
        let (bin, cases, _root) = fixture("files", r#"{"diagnostics":[]}"#, None);
        let root = cases.parent().unwrap();
        std::fs::write(&bin, "#!/bin/sh\nfor a; do d=\"$a\"; done\necho hi > \"$d/out.txt\"\necho '{\"diagnostics\":[]}'\n").unwrap();
        let case = cases.join("a/case1");
        std::fs::write(case.join("input/in.txt"), "x").unwrap();
        std::fs::create_dir_all(case.join("expected/files")).unwrap();
        std::fs::write(case.join("expected/files/in.txt"), "x").unwrap();
        std::fs::write(case.join("expected/files/out.txt"), "hi\n").unwrap();
        assert!(run_suite(&bin, &cases).failed.is_empty());
        assert_eq!(std::fs::read_to_string(case.join("input/in.txt")).unwrap(), "x");
        assert!(!case.join("input/out.txt").exists(), "the input is never written");
        std::fs::write(case.join("expected/files/out.txt"), "other\n").unwrap();
        assert_eq!(run_suite(&bin, &cases).failed.len(), 1);
        let _ = root;
    }

    #[test]
    fn empty_suite_passes() {
        let dir = std::env::temp_dir().join(format!("nerva-conf-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = run_suite(Path::new("/bin/true"), &dir);
        assert_eq!((s.total, s.failed.len()), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn matching_case_passes() {
        let (bin, cases, _root) = fixture("ok", r#"{"diagnostics":[]}"#, None);
        assert!(run_suite(&bin, &cases).failed.is_empty());
    }

    #[test]
    fn deliberately_wrong_case_fails() {
        let (bin, cases, _root) = fixture("bad", r#"{"diagnostics":[]}"#, Some(r#"[{"code":"E0001","file":"a.nrv","line":1,"col":1}]"#));
        let s = run_suite(&bin, &cases);
        assert_eq!(s.failed.len(), 1);
    }
}
