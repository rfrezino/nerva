//! The four sections of `nerva review`, as data (serialised for `--format=json`) and as text.
use serde::Serialize;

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
pub(super) struct NeedsHuman {
    pub file: String,
    pub name: String,
    pub reason: String,
}

#[derive(Serialize)]
pub(super) struct Summary {
    pub confidence: &'static str,
    pub business: usize,
    pub plumbing: usize,
    pub needs_human: usize,
    pub tests_changed: usize,
    pub base_checks: bool,
}

#[derive(Serialize)]
pub(super) struct Report {
    pub business: Vec<Business>,
    pub plumbing: Vec<Plumbing>,
    pub needs_human: Vec<NeedsHuman>,
    pub summary: Summary,
}

fn block(label: &str, text: &str) {
    println!("    {label}:");
    text.lines().for_each(|l| println!("      {l}"));
}

impl Report {
    pub fn print(&self) {
        println!("BUSINESS (read in full)");
        if self.business.is_empty() {
            println!("  none");
        }
        for b in &self.business {
            let pure = if b.pure { ", pure" } else { "" };
            println!("  {} {}  {}  [{}{pure}]  {}", b.kind, b.name, b.change, b.layer, b.file);
            if let Some(d) = &b.description {
                block("description", d);
            }
            if let Some(f) = &b.from {
                println!("    from: {f}");
            }
            if let Some(t) = &b.before {
                block("before", t);
            }
            if let Some(t) = &b.after {
                block("after", t);
            }
            if !b.tests.is_empty() {
                println!("    tests: {}", if self.summary.confidence == "incomplete" { format!("all {} (impact incomplete)", b.tests.len()) } else { b.tests.join(", ") });
            }
        }
        println!("PLUMBING (one line each)");
        if self.plumbing.is_empty() {
            println!("  none");
        }
        for p in &self.plumbing {
            println!("  {} {}  {}: {}", p.kind, p.name, p.file, p.sentence);
        }
        println!("NEEDS A HUMAN");
        if self.needs_human.is_empty() {
            println!("  none");
        }
        for n in &self.needs_human {
            println!("  {}  {}: {}", n.name, n.file, n.reason);
        }
        let s = &self.summary;
        println!("confidence: {}  business: {}  plumbing: {}  needs a human: {}  tests changed: {}", s.confidence, s.business, s.plumbing, s.needs_human, s.tests_changed);
        if !s.base_checks {
            println!("base does not check: plumbing changes are treated as needs a human");
        }
    }
}
