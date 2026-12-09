//! Diagnostic schema (RFC-009 draft): stable code, severity, location, message,
//! optional symbol and suggested fix. Conformance compares code + location only.
use serde::Serialize;
use serde_json::Value;
use std::fmt;

pub const SCHEMA_VERSION: u32 = 1;

/// A further location a diagnostic points at (RFC-029): the declaration a name collides with, the other candidates.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Related {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub message: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub code: String,
    pub severity: String,
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_fix: Option<String>,
    /// The text of line `line`, filled in by the CLI so a reader (or an agent) need not open the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Further locations; omitted from JSON when empty, so `schema_version` stays 1.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<Related>,
}

/// A source line with carets under `width` columns from `col` (1-based), like Python's syntax errors:
///   13 |     assert f(x) == y
///      |     ^^^^^^^^^^^^^^^^
pub fn snippet(line: u32, col: u32, text: &str, width: usize) -> String {
    let no = line.to_string();
    let indent: String = text.chars().take(col.saturating_sub(1) as usize).map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
    format!("  {no} | {text}\n  {} | {indent}{}", " ".repeat(no.len()), "^".repeat(width.max(1)))
}

impl Diagnostic {
    pub fn error(code: &str, file: &str, line: u32, col: u32, message: impl Into<String>) -> Self {
        Diagnostic {
            code: code.into(),
            severity: "error".into(),
            file: file.into(),
            line,
            col,
            message: message.into(),
            symbol: None,
            suggested_fix: None,
            source: None,
            related: vec![],
        }
    }
    /// Valid code the compiler suggests improving (RFC-023); never fails a build.
    pub fn recommendation(code: &str, file: &str, line: u32, col: u32, message: impl Into<String>) -> Self {
        Diagnostic { severity: "recommendation".into(), ..Diagnostic::error(code, file, line, col, message) }
    }
    pub fn warning(code: &str, file: &str, line: u32, col: u32, message: impl Into<String>) -> Self {
        Diagnostic { severity: "warning".into(), ..Diagnostic::error(code, file, line, col, message) }
    }
    pub fn symbol(mut self, s: impl Into<String>) -> Self {
        self.symbol = Some(s.into());
        self
    }
    pub fn fix(mut self, f: impl Into<String>) -> Self {
        self.suggested_fix = Some(f.into());
        self
    }
    pub fn also(mut self, file: &str, line: u32, col: u32, message: impl Into<String>) -> Self {
        self.related.push(Related { file: file.into(), line, col, message: message.into() });
        self
    }
    pub fn is_error(&self) -> bool {
        self.severity == "error"
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}:{}: {}[{}]: {}", self.file, self.line, self.col, self.severity, self.code, self.message)?;
        if let Some(src) = &self.source {
            write!(f, "\n{}", snippet(self.line, self.col, src, 1))?;
        }
        for r in &self.related {
            write!(f, "\n  also: {}:{}:{}: {}", r.file, r.line, r.col, r.message)?;
        }
        if let Some(fix) = &self.suggested_fix {
            write!(f, "\n  fix: {fix}")?;
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub diagnostics: Vec<Diagnostic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
}

pub fn sort(d: &mut [Diagnostic]) {
    d.sort_by(|a, b| (&a.file, a.line, a.col, &a.code).cmp(&(&b.file, b.line, b.col, &b.code)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn related_prints_between_the_snippet_and_the_fix_and_is_omitted_from_json_when_empty() {
        let d = Diagnostic::error("E1102", "a.nrv", 2, 3, "taken").fix("choose another").also("b.nrv", 4, 5, "declared here");
        let mut shown = d.clone();
        shown.source = Some("  let x = 1".into());
        let text = shown.to_string();
        let (also, fix) = (text.find("also: b.nrv:4:5: declared here").unwrap(), text.find("fix: choose another").unwrap());
        assert!(text.find("^").unwrap() < also && also < fix, "{text}");
        assert_eq!(serde_json::to_value(&d).unwrap()["related"][0], serde_json::json!({"file": "b.nrv", "line": 4, "col": 5, "message": "declared here"}));
        assert!(serde_json::to_value(Diagnostic::error("E0001", "a.nrv", 1, 1, "x")).unwrap().get("related").is_none());
    }
}
