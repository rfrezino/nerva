//! Test coverage (RFC-031): which functions, branches and statements of the user's files the tests reached.
//! Hits are node addresses in the one `Arc<Program>` the tests ran against, so the report must be built from that same program.
use nerva_parser::*;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Serialize, Debug, Default, Clone, Copy, PartialEq)]
pub struct Metric {
    pub hit: usize,
    pub total: usize,
}

impl Metric {
    /// Percent hit; an empty total counts as fully covered.
    pub fn pct(&self) -> f64 {
        if self.total == 0 { 100.0 } else { self.hit as f64 * 100.0 / self.total as f64 }
    }
}

/// Something never reached: a `branch`, a `statement` or a `fn` (named `Class.fn`).
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Miss {
    pub line: u32,
    pub col: u32,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
}

#[derive(Serialize, Debug, Default, Clone)]
pub struct FileCoverage {
    pub file: String,
    pub functions: Metric,
    pub branches: Metric,
    pub statements: Metric,
    pub uncovered: Vec<Miss>,
}

#[derive(Serialize, Debug, Default, Clone)]
pub struct Coverage {
    pub functions: Metric,
    pub branches: Metric,
    pub statements: Metric,
    pub files: Vec<FileCoverage>,
}

struct Walk<'a> {
    hits: &'a HashSet<usize>,
    out: FileCoverage,
}

impl Walk<'_> {
    fn count(&mut self, addr: usize, pos: Pos, kind: &'static str, name: Option<String>, needs: Vec<String>) {
        let m = match kind {
            "fn" => &mut self.out.functions,
            "branch" => &mut self.out.branches,
            _ => &mut self.out.statements,
        };
        m.total += 1;
        if self.hits.contains(&addr) {
            m.hit += 1;
        } else {
            self.out.uncovered.push(Miss { line: pos.line, col: pos.col, kind, name, needs });
        }
    }
}

impl Visit for Walk<'_> {
    fn func(&mut self, f: &FnDecl) {
        self.count(f as *const _ as usize, f.pos, "fn", Some(f.name.clone()), f.needs.iter().map(|n| n.name.clone()).collect());
    }

    fn stmt(&mut self, s: &Stmt) {
        let pos = match s {
            Stmt::Let { pos, .. } | Stmt::Assert { pos, .. } | Stmt::For { pos, .. } | Stmt::Bind { pos, .. } | Stmt::Assign { pos, .. } | Stmt::Defer { pos, .. } | Stmt::Continue { pos } | Stmt::Break { pos } | Stmt::Return { pos, .. } | Stmt::When { pos, .. } => *pos,
            Stmt::Expr { expr } => expr.pos,
        };
        self.count(s as *const _ as usize, pos, "statement", None, vec![]);
    }

    fn branch(&mut self, b: &Block) {
        self.count(b as *const _ as usize, b.pos, "branch", None, vec![]);
    }

    fn arm(&mut self, a: &Arm) {
        self.count(a as *const _ as usize, a.pos, "branch", None, vec![]);
    }
}

/// The coverage of every non-external file of `p`, given the node addresses the tests reached.
pub(crate) fn report(p: &Program, hits: &HashSet<usize>) -> Coverage {
    let mut cov = Coverage::default();
    for f in p.files.iter().filter(|f| !f.external) {
        let mut w = Walk { hits, out: FileCoverage { file: f.name.clone(), ..FileCoverage::default() } };
        for i in &f.items {
            let fns: &[FnDecl] = match i {
                Item::Fn(d) => std::slice::from_ref(d),
                Item::Implementation(m) => &m.fns,
                _ => &[],
            };
            fns.iter().filter(|d| d.foreign.is_none()).for_each(|d| walk_fn(&mut w, d));
        }
        let o = w.out;
        if o.functions.total + o.branches.total + o.statements.total == 0 {
            continue;
        }
        for (all, m) in [(&mut cov.functions, o.functions), (&mut cov.branches, o.branches), (&mut cov.statements, o.statements)] {
            all.hit += m.hit;
            all.total += m.total;
        }
        cov.files.push(o);
    }
    cov
}
