//! Recording into the reference table (RFC-029). Every method is a side effect of a lookup the checker
//! already makes; none changes a diagnostic or a type.
use super::*;

fn chars(s: &str) -> u32 {
    s.chars().count() as u32
}

impl Ck {
    pub(super) fn site(&self, pos: Pos, len: u32, kind: &'static str) -> Site {
        Site { file: self.file.clone(), line: pos.line, col: pos.col, len, kind, in_fn: self.in_fn.clone() }
    }

    /// The symbol a name in the type namespace denotes.
    pub(super) fn type_key(&self, n: &str) -> Option<String> {
        let kind = if self.impls.contains_key(n) {
            "impl"
        } else if self.contracts.contains_key(n) {
            "contract"
        } else if self.class_fields.contains_key(n) {
            "class"
        } else if self.records.contains_key(n) {
            "record"
        } else if self.types.contains_key(n) || self.enums.contains_key(n) {
            "type"
        } else if self.classes.contains(n) {
            "class"
        } else if self.apps.contains(n) {
            "app"
        } else {
            return None;
        };
        Some(format!("{kind}:{n}"))
    }

    /// A bare variant used as a value or a pattern: its enum type, with a `variant:` reference site.
    pub(super) fn use_variant(&mut self, name: &str, pos: Pos) -> Ty {
        let en = self.variants[name].clone();
        let m = self.type_module[&en].clone();
        self.visible(&en, &m, pos);
        let s = self.site(pos, chars(name), "variant");
        self.refs.add(format!("variant:{name}"), s);
        Ty::Named(en)
    }

    pub(super) fn use_type(&mut self, n: &str, pos: Pos, kind: &'static str) {
        if let Some(k) = self.type_key(n) {
            let s = self.site(pos, chars(n), kind);
            self.refs.add(k, s);
        }
    }

    /// `Class.fn` (head and function segment) or a free `fn`.
    pub(super) fn use_fn(&mut self, full: &str, pos: Pos, kind: &'static str) {
        let seg = match full.split_once('.') {
            // `self.f`: `self` stands for the class (kind "self", so rename leaves the text alone); the function starts after `self.`
            Some((class, f)) if self.self_sites.contains(&pos) => {
                if let Some(k) = self.type_key(class) {
                    let s = self.site(pos, 4, "self");
                    self.refs.add(k, s);
                }
                Pos { line: pos.line, col: pos.col + 5 }.pipe(|p| (p, f))
            }
            Some((class, f)) => {
                self.use_type(class, pos, kind);
                Pos { line: pos.line, col: pos.col + chars(class) + 1 }.pipe(|p| (p, f))
            }
            None => (pos, full),
        };
        let s = self.site(seg.0, chars(seg.1), kind);
        self.refs.add(format!("fn:{full}"), s);
    }

    /// `Contract.op`: the contract and the operation segment.
    pub(super) fn use_op(&mut self, contract: &str, op: &str, pos: Pos, kind: &'static str) {
        self.use_type(contract, pos, kind);
        let at = Pos { line: pos.line, col: pos.col + chars(contract) + 1 };
        let s = self.site(at, chars(op), kind);
        self.refs.add(format!("op:{contract}.{op}"), s);
    }

    pub(super) fn use_field(&mut self, record: &str, field: &str, at: Pos) {
        let s = self.site(at, chars(field), "field");
        self.refs.add(format!("field:{record}.{field}"), s);
    }

    /// `f(x: a)`: each written argument name is a use of the parameter `x` of `f` (rename edits it).
    pub(super) fn use_arg_names(&mut self, full: &str, an: Option<(Vec<String>, Vec<Pos>)>) {
        for (n, at) in an.into_iter().flat_map(|(ns, ps)| ns.into_iter().zip(ps)) {
            let s = self.site(at, chars(&n), "local");
            self.refs.add(format!("local:{full}#{n}"), s);
        }
    }

    pub(super) fn use_test_fn(&mut self, class: &str, func: &str, at: Pos) {
        let full = format!("{class}.{func}");
        let s = self.site(at, chars(func), "test_fn");
        if self.fns.contains_key(&full) {
            self.refs.add(format!("fn:{full}"), s);
        } else if let Some(keys) = self.refs.impl_ops.get(&full).cloned() {
            keys.into_iter().for_each(|k| self.refs.add(k, s.clone()));
        }
    }

    pub(super) fn in_function(&self) -> bool {
        matches!(self.ctx, Ctx::Fn { .. })
    }

    pub(super) fn use_local(&mut self, name: &str, pos: Pos) {
        if self.in_function() {
            let s = self.site(pos, chars(name), "local");
            self.refs.add(format!("local:{}#{name}", self.in_fn), s);
        }
    }

    pub(super) fn decl_local(&mut self, name: &str, pos: Pos, kind: &'static str) {
        if self.in_function() && !self.external {
            let s = Site { in_fn: String::new(), ..self.site(pos, chars(name), "declaration") };
            self.refs.declare(format!("local:{}#{name}", self.in_fn), kind, s, self.external, false);
        }
    }

    pub(super) fn decl(&mut self, key: String, kind: &'static str, pos: Pos, name: &str, foreign: bool) {
        let s = Site { in_fn: String::new(), ..self.site(pos, chars(name), "declaration") };
        self.refs.declare(key, kind, s, self.external, foreign);
    }
}

trait Pipe: Sized {
    fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
        f(self)
    }
}
impl<T> Pipe for T {}
