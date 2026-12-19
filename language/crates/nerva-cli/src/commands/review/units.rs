//! A declaration is a unit keyed by name (`Class.fn`, `Class`, `Contract`, ...). Its extent runs from its line (and
//! the comment lines right above it) to the line before the next sibling, so two versions of a project compare
//! unit by unit, whatever file a unit sits in.
use crate::ir::ty;
use nerva_parser::{description_text, walk_fn, DeclKind, Expr, ExprKind, FnDecl, Item, Member, Param, SourceFile, Visit};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone)]
pub(super) struct Unit {
    pub name: String,
    pub file: String,
    /// `usecase`, `infra`, `host`, `class`, `function`, `type`, `record`, `contract`, `composition`.
    pub kind: &'static str,
    pub layer: String,
    pub business: bool,
    pub description: Option<String>,
    pub needs: BTreeSet<String>,
    /// Public shape: a function's parameters and result, a class's keyword, `extends` and `satisfies`.
    pub sig: String,
    /// The source lines of the extent, trailing whitespace trimmed.
    pub text: String,
    /// A usecase function with no `needs` (RFC-038 D10).
    pub pure: bool,
    /// The keyword of the class a function belongs to; empty for anything else.
    pub owner: &'static str,
    /// The name `impact` takes for this unit; `None` when the graph has no node for it.
    pub impact: Option<String>,
    pub ops: BTreeMap<String, String>,
    pub binds: BTreeMap<String, String>,
    pub start: Option<String>,
    /// Reads of env, args or config (`env_or("PORT")`, `config_load(?)`) to how often the function makes them.
    pub reads: BTreeMap<String, usize>,
}

fn params(ps: &[Param]) -> String {
    ps.iter().map(|p| format!("{}: {}", p.name, ty(&p.ty))).collect::<Vec<_>>().join(", ")
}

struct Reads(BTreeMap<String, usize>);

impl Visit for Reads {
    fn expr(&mut self, e: &Expr) {
        if let ExprKind::Call { callee, args, .. } = &e.kind {
            if nerva_check::RAW_ENV.contains(&callee.as_str()) {
                // shortcut: a user function shadowing a builtin name counts as a read, fine until shadowing is allowed
                let key = match args.first().map(|a| &a.kind) {
                    Some(ExprKind::Str { value }) => format!("{callee}({value:?})"),
                    _ => format!("{callee}(?)"),
                };
                *self.0.entry(key).or_default() += 1;
            }
        }
    }
}

fn reads_of(d: &FnDecl) -> BTreeMap<String, usize> {
    let mut r = Reads(BTreeMap::new());
    walk_fn(&mut r, d);
    r.0
}

fn fn_sig(d: &FnDecl) -> String {
    let ret = d.ret.as_ref().map(|r| format!(" -> {}", ty(r))).unwrap_or_default();
    format!("{} fn({}){ret}", d.visibility.keyword(), params(&d.params))
}

/// Business logic is read in full: usecases, and types, records, contracts and plain classes in the business
/// folders or in no known folder (that widens what a human reads, never narrows it).
fn business_folder(file: &str) -> bool {
    !matches!(nerva_check::layer_of(&nerva_check::module_of(file)), Some("infra" | "host" | "composition"))
}

/// First line of an item, moved up over the `//` comment lines right above it.
fn with_comments(lines: &[&str], line: u32) -> usize {
    let mut s = (line as usize).clamp(1, lines.len().max(1));
    while s > 1 && lines.get(s - 2).is_some_and(|l| l.trim_start().starts_with("//")) {
        s -= 1;
    }
    s
}

/// Lines `from..=to` (1-based), each trimmed at the end, without trailing blank lines.
fn slice(lines: &[&str], from: usize, to: usize) -> String {
    let mut v: Vec<&str> = (from..=to.min(lines.len())).filter(|n| *n >= 1).map(|n| lines[n - 1].trim_end()).collect();
    while v.last().is_some_and(|l| l.is_empty()) {
        v.pop();
    }
    v.join("\n")
}

fn item_line(i: &Item) -> Option<u32> {
    Some(match i {
        Item::Type(d) => d.pos.line,
        Item::Fn(d) => d.pos.line,
        Item::Test(d) => d.pos.line,
        Item::Import(d) => d.pos.line,
        Item::Record(d) => d.pos.line,
        Item::Contract(d) => d.pos.line,
        Item::Class(d) => d.pos.line,
        Item::TestFor(d) => d.pos.line,
        Item::Application(d) => d.pos.line,
        Item::Implementation(_) => return None,
    })
}

/// Last line of the item that starts at `start`: the line before the next start in `starts`, or `eof`.
fn end_of(starts: &[usize], start: usize, eof: usize) -> usize {
    starts.iter().copied().filter(|s| *s > start).min().map_or(eof, |s| s - 1)
}

/// Every unit of one own (non-test) file of the raw program.
pub(super) fn units(file: &SourceFile, text: &str) -> Vec<Unit> {
    if file.external || file.name.starts_with("tests/") {
        return vec![];
    }
    let lines: Vec<&str> = text.lines().collect();
    let starts: Vec<usize> = file.items.iter().filter_map(item_line).map(|l| with_comments(&lines, l)).collect();
    let layer = nerva_check::layer_of(&nerva_check::module_of(&file.name)).unwrap_or("root").to_string();
    let base = |name: &str, kind: &'static str, business: bool, start: usize| Unit {
        name: name.into(),
        file: file.name.clone(),
        kind,
        layer: layer.clone(),
        business,
        text: slice(&lines, start, end_of(&starts, start, lines.len())),
        ..Default::default()
    };
    let by_folder = business_folder(&file.name);
    let mut out = vec![];
    for item in &file.items {
        let Some(line) = item_line(item) else { continue };
        let start = with_comments(&lines, line);
        match item {
            Item::Type(d) => out.push(Unit { impact: Some(d.name.clone()), ..base(&d.name, "type", by_folder, start) }),
            Item::Record(d) => out.push(Unit { impact: Some(d.name.clone()), ..base(&d.name, "record", by_folder, start) }),
            Item::Contract(d) => {
                let mut u = base(&d.name, "contract", by_folder, start);
                u.ops = d.ops.iter().map(|o| (o.name.clone(), format!("({}){}", params(&o.params), o.ret.as_ref().map(|r| format!(" -> {}", ty(r))).unwrap_or_default()))).collect();
                u.impact = Some(d.name.clone());
                out.push(u);
            }
            Item::Application(d) => {
                let mut u = base(&d.name, "composition", false, start);
                u.binds = d.binds.iter().map(|b| (b.contract.clone(), b.implementation.clone())).collect();
                u.start = d.start_fn();
                out.push(u);
            }
            Item::Fn(d) => {
                let mut u = base(&d.name, "function", by_folder, start);
                (u.sig, u.needs, u.impact) = (fn_sig(d), d.needs.iter().map(|n| n.name.clone()).collect(), Some(d.name.clone()));
                u.reads = reads_of(d);
                out.push(u);
            }
            Item::Class(c) => {
                let business = match c.kind {
                    DeclKind::Usecase => true,
                    DeclKind::Infra | DeclKind::Host => false,
                    DeclKind::Class => by_folder,
                };
                let kind = c.kind.keyword();
                // a class that satisfies a contract is one graph node (`impl:Class`), named by the class
                let has_fns = c.members.iter().any(|m| matches!(m, Member::Fn(_)));
                let member_line = |m: &Member| match m {
                    Member::Fn(d) => d.pos.line,
                    Member::Test(t) => t.pos.line,
                    Member::Field(f) => f.pos.line,
                };
                let class_line = line as usize;
                let mstarts: Vec<usize> = c.members.iter().map(|m| with_comments(&lines, member_line(m)).max(class_line)).collect();
                let close = (c.end.line as usize).max(class_line);
                let eof = close.saturating_sub(1).max(class_line);
                let first = mstarts.iter().copied().min();
                let header_end = first.map_or(close, |f| f.saturating_sub(1).max(class_line));
                let mut header = slice(&lines, start, header_end);
                let mut u = base(&c.name, kind, business, start);
                for (m, s) in c.members.iter().zip(&mstarts) {
                    let text = slice(&lines, *s, end_of(&mstarts, *s, eof));
                    match m {
                        Member::Field(_) => header = format!("{header}\n{text}"),
                        Member::Fn(d) => {
                            let mut f = Unit { name: format!("{}.{}", c.name, d.name), kind: "function", text, ..u.clone() };
                            f.description = None;
                            f.sig = fn_sig(d);
                            f.reads = reads_of(d);
                            f.needs = d.needs.iter().map(|n| n.name.clone()).collect();
                            f.owner = kind;
                            f.pure = c.kind == DeclKind::Usecase && f.needs.is_empty();
                            f.impact = Some(if c.satisfies.is_empty() { f.name.clone() } else { c.name.clone() });
                            out.push(f);
                        }
                        Member::Test(_) => {}
                    }
                }
                u.text = header;
                u.description = c.description.as_deref().map(description_text);
                u.sig = format!("{kind} extends {} satisfies {}", c.extends.as_deref().unwrap_or("-"), c.satisfies.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(","));
                u.impact = has_fns.then(|| c.name.clone());
                out.push(u);
            }
            Item::Test(_) | Item::TestFor(_) | Item::Import(_) | Item::Implementation(_) => {}
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Change {
    Added,
    Removed,
    Body,
    Moved,
    MovedChanged,
}

impl Change {
    pub fn text(self) -> &'static str {
        match self {
            Change::Added => "added",
            Change::Removed => "removed",
            Change::Body => "body changed",
            Change::Moved => "moved",
            Change::MovedChanged => "moved and changed",
        }
    }
}

pub(super) struct Diff<'a> {
    pub change: Change,
    pub base: Option<&'a Unit>,
    pub head: Option<&'a Unit>,
}

impl Diff<'_> {
    /// The unit as it stands now, or as it was when it is gone.
    pub fn unit(&self) -> &Unit {
        self.head.or(self.base).expect("a diff has a side")
    }
}

/// Units by name; equal text in another file is `moved`, not removed plus added.
pub(super) fn diff<'a>(base: &'a [Unit], head: &'a [Unit]) -> Vec<Diff<'a>> {
    let (b, h): (BTreeMap<&str, &Unit>, BTreeMap<&str, &Unit>) = (base.iter().map(|u| (u.name.as_str(), u)).collect(), head.iter().map(|u| (u.name.as_str(), u)).collect());
    let names: BTreeSet<&str> = b.keys().chain(h.keys()).copied().collect();
    let mut out = vec![];
    for n in names {
        let (bu, hu) = (b.get(n).copied(), h.get(n).copied());
        let change = match (bu, hu) {
            (None, Some(_)) => Change::Added,
            (Some(_), None) => Change::Removed,
            (Some(x), Some(y)) => match (x.text == y.text, x.file == y.file) {
                (true, true) => continue,
                (true, false) => Change::Moved,
                (false, true) => Change::Body,
                (false, false) => Change::MovedChanged,
            },
            (None, None) => continue,
        };
        out.push(Diff { change, base: bu, head: hu });
    }
    out.sort_by(|x, y| (&x.unit().file, &x.unit().name).cmp(&(&y.unit().file, &y.unit().name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(file: &str, src: &str) -> Vec<Unit> {
        let (toks, _) = nerva_lexer::lex(file, src);
        let items = nerva_parser::parse(file, toks).unwrap();
        units(&SourceFile { name: file.into(), items, external: false }, src)
    }

    #[test]
    fn extents_stop_at_the_next_sibling_and_drop_trailing_blanks() {
        let u = of("usecase/a.nrv", "usecase A \"d\" {\n  fn run() -> integer { 1 }\n\n  fn other() -> integer { 2 }\n}\n\ntype R = integer\n");
        let t = |n: &str| u.iter().find(|u| u.name == n).unwrap().text.clone();
        assert_eq!(t("A.run"), "  fn run() -> integer { 1 }");
        assert_eq!(t("A.other"), "  fn other() -> integer { 2 }");
        assert_eq!(t("A"), "usecase A \"d\" {");
        assert_eq!(t("R"), "type R = integer");
    }

    #[test]
    fn a_comment_above_belongs_to_the_declaration_below() {
        let u = of("usecase/a.nrv", "usecase A \"d\" {\n  fn run() -> integer { 1 }\n  // helper\n  fn other() -> integer { 2 }\n}\n");
        assert_eq!(u.iter().find(|u| u.name == "A.run").unwrap().text, "  fn run() -> integer { 1 }");
        assert!(u.iter().find(|u| u.name == "A.other").unwrap().text.starts_with("  // helper"));
    }

    #[test]
    fn reads_are_counted_by_builtin_and_literal_key() {
        let u = of("host/h.nrv", "host H \"d\" {\n  fn run() -> unit needs Env {\n    let a = env_or(\"A\", \"\")\n    let b = env_or(\"A\", \"\")\n    let c = env_or(a, \"\")\n  }\n}\n");
        let r = &u.iter().find(|u| u.name == "H.run").unwrap().reads;
        assert_eq!(r.get("env_or(\"A\")"), Some(&2));
        assert_eq!(r.get("env_or(?)"), Some(&1));
    }

    #[test]
    fn equal_text_in_another_file_is_moved() {
        let a = of("misc/a.nrv", "usecase A \"d\" {\n  fn run() -> integer { 1 }\n}\n");
        let b = of("usecase/a.nrv", "usecase A \"d\" {\n  fn run() -> integer { 1 }\n}\n");
        assert!(diff(&a, &b).iter().all(|d| d.change == Change::Moved));
        assert_eq!(diff(&a, &b).len(), 2);
    }
}
