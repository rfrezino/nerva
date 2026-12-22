//! The five sections of `nerva review`, as data (serialised for `--format=json`) and as text.
use super::group::Check;
use serde::Serialize;
use std::io::IsTerminal;

/// What a person using the product can now do differently: one entry per usecase, no code.
#[derive(Serialize)]
pub(super) struct Product {
    pub name: String,
    pub file: String,
    /// `new`, `removed`, `description changed` or `behaviour changed`.
    pub change: &'static str,
    pub description: String,
    /// The description it had before, when the description changed.
    pub was: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Business {
    pub name: String,
    pub file: String,
    pub kind: &'static str,
    pub layer: String,
    pub change: &'static str,
    pub description: Option<String>,
    pub pure: bool,
    pub from: Option<String>,
    pub before: Option<String>,
    pub after: Option<String>,
    pub tests: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct Plumbing {
    pub name: String,
    pub file: String,
    pub kind: &'static str,
    pub layer: String,
    pub change: &'static str,
    pub sentence: String,
    pub from: Option<String>,
    pub tests: Vec<String>,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct NeedsReview {
    pub file: String,
    pub name: String,
    pub reason: String,
}

#[derive(Serialize)]
pub(super) struct Summary {
    pub confidence: &'static str,
    pub business: usize,
    pub plumbing: usize,
    pub needs_review: usize,
    pub tests_changed: usize,
    pub base_checks: bool,
}

#[derive(Serialize)]
pub(super) struct Report {
    /// The text view's grouping of `needs_review`; JSON keeps the flat list.
    #[serde(skip)]
    pub check: Vec<Check>,
    #[serde(skip)]
    pub tests_added: Vec<String>,
    #[serde(skip)]
    pub tests_removed: Vec<String>,
    pub product: Vec<Product>,
    pub business: Vec<Business>,
    pub plumbing: Vec<Plumbing>,
    pub needs_review: Vec<NeedsReview>,
    pub summary: Summary,
}

/// ANSI colour, only for a person at a terminal (`NO_COLOR` turns it off).
struct Paint(bool);

impl Paint {
    fn on(&self, code: &str, text: &str) -> String {
        if self.0 { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() }
    }
    fn head(&self, text: &str) {
        println!("{}", self.on("1", text));
    }
}

impl Report {
    pub fn print(&self) {
        let paint = Paint(std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none());
        paint.head("PRODUCT (what users can do)");
        if self.product.is_empty() {
            println!("  no change to any usecase");
        }
        for p in &self.product {
            match &p.was {
                Some(was) => println!("  {}  {}\n    from: {}\n    to:   {}", p.change, p.name, paint.on("31", was), paint.on("32", &p.description)),
                None => println!("  {}  {}: {}", p.change, p.name, p.description),
            }
        }
        self.tests_added.iter().for_each(|t| println!("  test added: \"{t}\""));
        self.tests_removed.iter().for_each(|t| println!("  {}", paint.on("31", &format!("test removed: \"{t}\""))));

        if self.check.is_empty() {
            paint.head("NEEDS REVIEW");
            println!("  none");
        } else {
            paint.head(&format!("NEEDS REVIEW ({} to check)", self.check.len()));
        }
        for (n, c) in self.check.iter().enumerate() {
            println!("  {}. {}", n + 1, paint.on("33", &c.title));
            c.facts.iter().for_each(|f| println!("       {f}"));
            println!("       why: {}", c.why);
            println!("       {}", paint.on("2", &c.file));
        }

        // no source here: git already shows it, and JSON carries it for tools
        paint.head("BUSINESS (logic that changed)");
        if self.business.is_empty() {
            println!("  none");
        }
        for b in &self.business {
            let untested = b.tests.is_empty() && b.kind == "function" && b.change != "removed";
            let note = if untested { paint.on("31", "  (no test runs it)") } else { String::new() };
            println!("  {} {}  {}  {}{note}", b.kind, b.name, b.change, b.file);
            if let Some(f) = &b.from {
                println!("    from: {f}");
            }
        }
        // said once for the section: the same tests usually run every changed piece
        let tests: std::collections::BTreeSet<&str> = self.business.iter().flat_map(|b| &b.tests).map(|t| t.split("::").last().unwrap_or(t)).collect();
        match (self.summary.confidence, tests.len()) {
            (_, 0) => {}
            ("incomplete", n) => println!("  run by: all {n} tests (impact incomplete)"),
            (_, 1..=3) => println!("  run by: {}", tests.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", ")),
            (_, n) => println!("  run by: {n} tests"),
        }
        paint.head("PLUMBING (one line each)");
        if self.plumbing.is_empty() {
            println!("  none");
        }
        for p in &self.plumbing {
            println!("  {} {}  {}: {}", p.kind, p.name, p.file, p.sentence);
        }
        let s = &self.summary;
        println!("confidence: {}  business: {}  plumbing: {}  needs review: {}  tests changed: {}", s.confidence, s.business, s.plumbing, s.needs_review, s.tests_changed);
        if !s.base_checks {
            println!("base does not check: plumbing changes are treated as needs review");
        }
    }
}
