//! Language-neutral compiler conformance runner. Any executable that speaks
//! `<compiler> <command> --format=json [args] <input-dir>` can be tested.
//! Diagnostics are compared by code + location only; messages are never compared.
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

fn run_case(compiler: &Path, case: &Path) -> Result<(), String> {
    let spec: Case = toml::from_str(&std::fs::read_to_string(case.join("case.toml")).map_err(|e| e.to_string())?).map_err(|e| format!("case.toml: {e}"))?;
    let out = Command::new(compiler)
        .arg(&spec.command)
        .arg("--format=json")
        .args(&spec.args)
        .arg(case.join("input"))
        .output()
        .map_err(|e| format!("cannot run compiler: {e}"))?;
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
    Ok(())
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

    fn fixture(name: &str, compiler_json: &str, expected_diag: Option<&str>) -> (PathBuf, PathBuf) {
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
        (bin, root.join("cases"))
    }

    #[test]
    fn empty_suite_passes() {
        let dir = std::env::temp_dir().join(format!("nerva-conf-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = run_suite(Path::new("/bin/true"), &dir);
        assert_eq!((s.total, s.failed.len()), (0, 0));
    }

    #[test]
    fn matching_case_passes() {
        let (bin, cases) = fixture("ok", r#"{"diagnostics":[]}"#, None);
        assert!(run_suite(&bin, &cases).failed.is_empty());
    }

    #[test]
    fn deliberately_wrong_case_fails() {
        let (bin, cases) = fixture("bad", r#"{"diagnostics":[]}"#, Some(r#"[{"code":"E0001","file":"a.nrv","line":1,"col":1}]"#));
        let s = run_suite(&bin, &cases);
        assert_eq!(s.failed.len(), 1);
    }
}
