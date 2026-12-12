//! The reference table (RFC-029): every name the checker resolves, with the exact position of the name token.
//! `explain --refs` and `rename` read it; nothing here searches or lexes text. A symbol key is
//! `<kind>:<canonical name>`: `class:`, `impl:`, `contract:`, `record:`, `type:` (newtype), `app:`, `fn:Class.fn`,
//! `op:Contract.op`, `field:Record.f`, `local:Class.fn#name` (a parameter or a local of a function) and
//! `module:<path>` (the path of an `import` of an own module; `nerva check` moves files with it).
use serde::Serialize;
use std::collections::BTreeMap;

/// One occurrence of a name: `len` characters from `col` (1-based, in characters) on `line`.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Site {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub len: u32,
    pub kind: &'static str,
    /// The function or test that contains the site (the "who"); empty for a declaration.
    #[serde(rename = "in")]
    pub in_fn: String,
}

#[derive(Clone, Debug)]
pub struct Decl {
    /// `class`, `implementation`, `contract`, `record`, `newtype`, `application`, `function`, `operation`, `field`, `parameter` or `local`.
    pub kind: &'static str,
    /// The part of the name that the sites spell: `fn` of `Class.fn`.
    pub bare: String,
    pub external: bool,
    pub foreign: bool,
    /// `usecase` for a class declared with that keyword (RFC-038); `None` for everything else.
    pub decl_kind: Option<&'static str>,
    pub sites: Vec<Site>,
}

#[derive(Clone, Debug, Default)]
pub struct Refs {
    pub decls: BTreeMap<String, Decl>,
    pub uses: BTreeMap<String, Vec<Site>>,
    /// `http_serve` calls whose handler is not a string literal: they may name any function.
    pub unresolved_handlers: Vec<Site>,
    /// `Impl.f` to the `op:Contract.f` keys it implements.
    pub impl_ops: BTreeMap<String, Vec<String>>,
    /// `fn:Child.f` to the `fn:Root.f` it overrides (RFC-035 D6): an override family renames together.
    pub overrides: BTreeMap<String, String>,
}

fn bare_of(key: &str) -> &str {
    let name = key.split_once(':').map_or(key, |(_, n)| n);
    name.rsplit(['.', '#']).next().unwrap_or(name)
}

impl Refs {
    pub fn declare(&mut self, key: String, kind: &'static str, site: Site, external: bool, foreign: bool) {
        let bare = bare_of(&key).to_string();
        let d = self.decls.entry(key).or_insert(Decl { kind, bare, external, foreign, decl_kind: None, sites: vec![] });
        d.sites.push(site);
    }

    /// Every site of a symbol and of the overrides that depend on it.
    pub fn family_sites(&self, key: &str) -> Vec<Site> {
        let mut all = self.sites(key);
        // an infra with private helpers is one declaration with a `class:` and an `impl:` key (RFC-038 D4)
        if let Some(n) = key.strip_prefix("class:").filter(|n| self.decls.contains_key(&format!("impl:{n}"))) {
            all.extend(self.sites(&format!("impl:{n}")));
        }
        for (child, root) in &self.overrides {
            if root == key {
                all.extend(self.sites(child));
            }
        }
        all.sort_by(|a, b| (&a.file, a.line, a.col, a.len).cmp(&(&b.file, b.line, b.col, b.len)));
        all.dedup_by(|a, b| (&a.file, a.line, a.col, a.len) == (&b.file, b.line, b.col, b.len));
        all
    }

    pub fn add(&mut self, key: String, site: Site) {
        self.uses.entry(key).or_default().push(site);
    }

    /// Lowering clones the bodies of `test for` tests, so one position can be recorded several times.
    pub fn finish(&mut self) {
        let tidy = |v: &mut Vec<Site>| {
            v.sort_by(|a, b| (&a.file, a.line, a.col, a.len).cmp(&(&b.file, b.line, b.col, b.len)));
            v.dedup_by(|a, b| (&a.file, a.line, a.col, a.len) == (&b.file, b.line, b.col, b.len));
        };
        self.decls.values_mut().for_each(|d| tidy(&mut d.sites));
        self.uses.values_mut().for_each(tidy);
        self.unresolved_handlers.sort_by(|a, b| (&a.file, a.line, a.col).cmp(&(&b.file, b.line, b.col)));
        self.unresolved_handlers.dedup_by(|a, b| (&a.file, a.line, a.col) == (&b.file, b.line, b.col));
    }

    /// Every site of a symbol, declaration first within each file position order.
    pub fn sites(&self, key: &str) -> Vec<Site> {
        let mut all: Vec<Site> = self.decls.get(key).map(|d| d.sites.clone()).unwrap_or_default();
        all.extend(self.uses.get(key).cloned().unwrap_or_default());
        all.sort_by(|a, b| (&a.file, a.line, a.col, a.len).cmp(&(&b.file, b.line, b.col, b.len)));
        all.dedup_by(|a, b| (&a.file, a.line, a.col, a.len) == (&b.file, b.line, b.col, b.len));
        all
    }

    /// The declarations a user-written symbol can mean: `Name`, `Class.fn`, `Contract.op`, `Impl.op`,
    /// `Record.field`, `Class.fn#local` or `Class.fn.param`.
    pub fn resolve(&self, sym: &str) -> Vec<String> {
        let has = |k: &String| self.decls.contains_key(k);
        let mut out: Vec<String> = vec![];
        if sym.contains('#') {
            out.push(format!("local:{sym}"));
        } else if !sym.contains('.') {
            out.extend(["class", "impl", "contract", "record", "type", "variant", "app", "fn"].iter().map(|k| format!("{k}:{sym}")));
        } else {
            out.extend(["fn", "op", "field"].iter().map(|k| format!("{k}:{sym}")));
            out.extend(self.impl_ops.get(sym).cloned().unwrap_or_default());
            if let Some((f, p)) = sym.rsplit_once('.') {
                out.push(format!("local:{f}#{p}"));
            }
        }
        out.retain(has);
        out.sort();
        out.dedup();
        // one declaration with two keys (an infra with helpers): name the class key only
        let twin: Vec<String> = out.iter().filter_map(|k| k.strip_prefix("impl:").map(|n| format!("class:{n}"))).filter(|c| out.contains(c)).collect();
        out.retain(|k| !k.strip_prefix("impl:").is_some_and(|n| twin.contains(&format!("class:{n}"))));
        out
    }

    /// Declared names close to `sym` (same text ignoring case, or sharing a prefix), for "did you mean".
    pub fn close_matches(&self, sym: &str) -> Vec<String> {
        let low = sym.to_lowercase();
        let mut v: Vec<String> = self
            .decls
            .iter()
            .filter(|(k, d)| !d.external && !k.starts_with("local:") && { let n = k.split_once(':').map_or(k.as_str(), |x| x.1).to_lowercase(); n == low || n.ends_with(&format!(".{low}")) || n.starts_with(&low) || low.starts_with(&n) })
            .map(|(k, _)| k.split_once(':').map_or(k.clone(), |x| x.1.to_string()))
            .collect();
        v.sort();
        v.dedup();
        v.truncate(3);
        v
    }
}

#[cfg(test)]
mod tests {
    use crate::check_refs;
    use nerva_parser::{lower, Program, SourceFile};

    fn table(files: &[(&str, &str, bool)]) -> crate::Refs {
        let files = files
            .iter()
            .map(|(name, src, external)| {
                let (toks, errs) = nerva_lexer::lex(name, src);
                assert!(errs.is_empty());
                SourceFile { name: name.to_string(), items: nerva_parser::parse(name, toks).unwrap(), external: *external }
            })
            .collect();
        let (diags, refs) = check_refs(&lower(&Program { files }));
        assert!(diags.iter().all(|d| !d.is_error()), "{diags:?}");
        refs
    }

    const SRC: &str = "type Cents = integer\n\ntype Order {\n  total: Cents,\n}\n\ncontract Store {\n  fn save(o: Order) -> integer\n}\n\nclass Shop {\n  fn buy(cents: Cents) -> integer needs Store {\n    let o = Order(cents)\n    let t = \"é\" + Shop.name()\n    let u = o.total\n    Store.save(o)\n  }\n\n  fn name() -> text { \"x\" }\n}\n";
    const TESTS: &str = "import usecase.shop\n\ntest for Shop {\n  setup {\n    assert Shop.name() == \"x\"\n  }\n\n  test fn name \"A\" {\n    assert 1 == 1\n  }\n\n  test \"B\" {\n    assert 1 == 1\n  }\n}\n";

    fn sites(r: &crate::Refs, key: &str, file: &str) -> Vec<(u32, u32, u32, &'static str)> {
        r.sites(key).iter().filter(|s| s.file == file).map(|s| (s.line, s.col, s.len, s.kind)).collect()
    }

    #[test]
    fn every_resolution_site_records_symbol_position_length_and_kind() {
        let r = table(&[("usecase/shop.nrv", SRC, false)]);
        let f = "usecase/shop.nrv";
        assert_eq!(sites(&r, "type:Cents", f), [(1, 6, 5, "declaration"), (4, 10, 5, "type"), (12, 17, 5, "type")]);
        assert_eq!(sites(&r, "record:Order", f), [(3, 6, 5, "declaration"), (8, 14, 5, "type"), (13, 13, 5, "call")]);
        assert_eq!(sites(&r, "contract:Store", f), [(7, 10, 5, "declaration"), (12, 41, 5, "needs"), (16, 5, 5, "call")]);
        assert_eq!(sites(&r, "op:Store.save", f), [(8, 6, 4, "declaration"), (16, 11, 4, "call")]);
        assert_eq!(sites(&r, "field:Order.total", f), [(4, 3, 5, "declaration"), (15, 15, 5, "field")]);
        assert_eq!(sites(&r, "local:Shop.buy#o", f), [(13, 9, 1, "declaration"), (15, 13, 1, "local"), (16, 16, 1, "local")]);
        assert_eq!(sites(&r, "local:Shop.buy#cents", f), [(12, 10, 5, "declaration"), (13, 19, 5, "local")]);
        assert_eq!(r.decls["fn:Shop.name"].kind, "function");
        assert_eq!(r.resolve("Shop.buy#o"), ["local:Shop.buy#o"]);
        assert_eq!(r.resolve("Shop.buy.o"), ["local:Shop.buy#o"]);
    }

    #[test]
    fn a_dotted_token_is_one_site_per_segment_and_columns_count_characters() {
        // the `é` before `Shop.name()` is two bytes: the columns are characters
        let r = table(&[("usecase/shop.nrv", SRC, false)]);
        assert_eq!(sites(&r, "class:Shop", "usecase/shop.nrv"), [(11, 7, 4, "declaration"), (14, 19, 4, "call")]);
        assert_eq!(sites(&r, "fn:Shop.name", "usecase/shop.nrv"), [(14, 24, 4, "call"), (19, 6, 4, "declaration")]);
    }

    #[test]
    fn lowered_test_clones_are_recorded_once_and_test_fn_and_target_are_sites() {
        let r = table(&[("usecase/shop.nrv", SRC, false), ("tests/usecase/shop.nrvt", TESTS, false)]);
        let f = "tests/usecase/shop.nrvt";
        assert_eq!(sites(&r, "class:Shop", f), [(3, 10, 4, "test_target"), (5, 12, 4, "call")]);
        // `setup` is copied into both tests: its call is one site, not two
        assert_eq!(sites(&r, "fn:Shop.name", f), [(5, 17, 4, "call"), (8, 11, 4, "test_fn")]);
    }

    #[test]
    fn package_and_prelude_files_are_tagged_external() {
        let r = table(&[("usecase/lib.nrv", "class Lib {\n  fn f() -> integer { 1 }\n}\n", true), ("usecase/shop.nrv", SRC, false)]);
        assert!(r.decls["fn:Lib.f"].external && r.decls["class:Lib"].external);
        assert!(!r.decls["class:Shop"].external);
        // external locals are not declared: a package is never renamed, so its bindings need no table
        assert!(!r.decls.keys().any(|k| k.starts_with("local:Lib")));
    }

    #[test]
    fn an_import_of_an_own_module_is_a_module_site_of_kind_import() {
        let r = table(&[("usecase/shop.nrv", SRC, false), ("tests/usecase/shop.nrvt", TESTS, false)]);
        assert_eq!(sites(&r, "module:usecase.shop", "tests/usecase/shop.nrvt"), [(1, 8, 12, "import")]);
        let r = table(&[("usecase/lib.nrv", "class Lib {\n  fn f() -> integer { 1 }\n}\n", true), ("a.nrv", "import usecase.lib\nclass A {\n  fn f() -> integer { 1 }\n}\n", false)]);
        assert!(!r.uses.contains_key("module:usecase.lib"));
    }

    #[test]
    fn a_function_passed_to_map_is_an_fn_ref_site() {
        let src = "class A {\n  fn f(s: text) -> text { s }\n  fn g(xs: List<text>) -> List<text> { map(xs, A.f) }\n}\n";
        let r = table(&[("a.nrv", src, false)]);
        assert_eq!(sites(&r, "fn:A.f", "a.nrv"), [(2, 6, 1, "declaration"), (3, 50, 1, "fn_ref")]);
        assert_eq!(sites(&r, "class:A", "a.nrv").last(), Some(&(3, 48, 1, "fn_ref")));
    }

    #[test]
    fn a_server_handler_reference_is_an_fn_ref_site() {
        let src = "class A {\n  fn f(line: text) -> text { line }\n  fn g() needs Net { tcp_serve(7000, A.f, 0) }\n}\n";
        let r = table(&[("a.nrv", src, false)]);
        assert_eq!(sites(&r, "fn:A.f", "a.nrv"), [(2, 6, 1, "declaration"), (3, 40, 1, "fn_ref")]);
    }
}
