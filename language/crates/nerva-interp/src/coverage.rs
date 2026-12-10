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
    fn count(&mut self, addr: usize, pos: Pos, kind: &'static str, name: Option<String>) {
        let m = match kind {
            "fn" => &mut self.out.functions,
            "branch" => &mut self.out.branches,
            _ => &mut self.out.statements,
        };
        m.total += 1;
        if self.hits.contains(&addr) {
            m.hit += 1;
        } else {
            self.out.uncovered.push(Miss { line: pos.line, col: pos.col, kind, name });
        }
    }

    fn func(&mut self, f: &FnDecl) {
        if f.foreign.is_some() {
            return;
        }
        self.count(f as *const _ as usize, f.pos, "fn", Some(f.name.clone()));
        self.block(&f.body);
    }

    fn block(&mut self, b: &Block) {
        for s in &b.stmts {
            let pos = match s {
                Stmt::Let { pos, .. } | Stmt::Assert { pos, .. } | Stmt::For { pos, .. } | Stmt::Bind { pos, .. } => *pos,
                Stmt::Expr { expr } => expr.pos,
            };
            self.count(s as *const _ as usize, pos, "statement", None);
            match s {
                Stmt::Let { value, .. } => self.expr(value),
                Stmt::Expr { expr } | Stmt::Assert { expr, .. } => self.expr(expr),
                Stmt::Bind { args, .. } => args.iter().for_each(|a| self.expr(a)),
                Stmt::For { iter, body, .. } => {
                    self.expr(iter);
                    self.block(body);
                }
            }
        }
        if let Some(t) = &b.tail {
            self.expr(t);
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Call { args, .. } | ExprKind::Spawn { args, .. } => args.iter().for_each(|a| self.expr(a)),
            ExprKind::Scope { body } => self.block(body),
            ExprKind::With { lock, body, .. } => {
                self.expr(lock);
                self.block(body);
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::If { cond, then, els } => {
                self.expr(cond);
                for b in [then, els] {
                    self.count(b as *const _ as usize, b.pos, "branch", None);
                    self.block(b);
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    self.count(a as *const _ as usize, a.pos, "branch", None);
                    self.expr(&a.body);
                }
            }
            ExprKind::Try { operand } | ExprKind::Neg { operand } | ExprKind::Not { operand } | ExprKind::Field { operand, .. } => self.expr(operand),
            _ => {}
        }
    }
}

/// The coverage of every non-external file of `p`, given the node addresses the tests reached.
pub(crate) fn report(p: &Program, hits: &HashSet<usize>) -> Coverage {
    let mut cov = Coverage::default();
    for f in p.files.iter().filter(|f| !f.external) {
        let mut w = Walk { hits, out: FileCoverage { file: f.name.clone(), ..FileCoverage::default() } };
        for i in &f.items {
            match i {
                Item::Fn(d) => w.func(d),
                Item::Implementation(m) => m.fns.iter().for_each(|d| w.func(d)),
                _ => {}
            }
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
