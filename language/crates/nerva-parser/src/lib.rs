//! Nerva parser: tokens to AST (`ast`), one syntax error at a time (`parse`), class lowering (`lower`).

mod ast;
mod describe;
mod lower;
mod names;
mod parse;
mod render;
mod visit;

pub use ast::*;
pub use describe::description_text;
pub use lower::lower;
pub use names::resolve as resolve_names;
pub use parse::{parse, KEYWORDS};
pub use render::{quote as quote_text, render_expr};
pub use visit::*;

#[cfg(test)]
mod private_tests {
    fn parse(src: &str) -> Result<Vec<crate::Item>, nerva_diagnostics::Diagnostic> {
        let (toks, _) = nerva_lexer::lex("t.nrv", src);
        crate::parse("t.nrv", toks)
    }

    #[test]
    fn private_and_public() {
        assert!(parse("class C { private fn f() -> integer { 1 } }").is_ok());
        assert!(parse("class C { private unsafe extern \"C\" fn f() -> integer needs X }").is_ok());
        assert!(parse("class C { private let x = 1 }").is_err());
        assert!(parse("class C { public fn f() -> integer { 1 } }").is_err());
        assert!(parse("class C { protected fn f() -> integer { 1 } }").is_ok());
        assert!(parse("class C { protected unsafe extern \"C\" fn f() -> integer needs X }").is_ok());
        assert!(parse("class C { private protected fn f() -> integer { 1 } }").is_err());
        assert!(parse("class C { protected private fn f() -> integer { 1 } }").is_err());
        assert!(parse("class C { protected let x = 1 }").is_err());
        assert!(parse("fn protected() -> integer { let protected = 1\n protected }").is_ok());
        assert!(parse("fn private() -> integer { let private = 1\n private }").is_ok());
    }
}

#[cfg(test)]
mod field_tests {
    fn parse(src: &str) -> Result<Vec<crate::Item>, nerva_diagnostics::Diagnostic> {
        let (toks, _) = nerva_lexer::lex("t.nrv", src);
        crate::parse("t.nrv", toks)
    }

    #[test]
    fn field_modifiers_and_assignment() {
        for ok in [
            "class C { field n: integer }",
            "class C { readonly field n: integer = 1 }",
            "class C { private field n: integer }",
            "class C { protected readonly field n: integer }",
            "class C { field n: integer\n fn f(self) -> unit { self.n = 1 } }",
            "class C { fn field() -> integer { let readonly = 1\n readonly } }",
            "fn f(a: integer) -> integer { a == 1 }",
        ] {
            assert!(parse(ok).is_ok(), "{ok}");
        }
        for bad in [
            "class C { public field n: integer }",
            "class C { readonly fn f() -> integer { 1 } }",
            "class C { private protected field n: integer }",
            "class C { fn f(a: integer) -> unit { a = 1 } }",
            "class C { fn f(x: integer, self) -> unit { } }",
            "class C { fn f(self: C) -> unit { } }",
            "contract K { fn f(self) -> integer }",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
mod usecase_tests {
    #[allow(clippy::result_large_err)]
    fn parse(src: &str) -> Result<Vec<crate::Item>, nerva_diagnostics::Diagnostic> {
        let (toks, _) = nerva_lexer::lex("t.nrv", src);
        crate::parse("t.nrv", toks)
    }

    #[test]
    fn usecase_parses_with_kind_and_description() {
        let items = parse("usecase A \"does a thing\" { fn run() -> unit { } }").unwrap();
        let crate::Item::Class(c) = &items[0] else { panic!() };
        assert_eq!(c.kind, crate::DeclKind::Usecase);
        assert_eq!(c.description.as_deref(), Some("does a thing"));
    }

    #[test]
    fn usecase_stays_a_legal_identifier() {
        assert!(parse("class C { fn usecase(usecase: text) -> text { usecase } }").is_ok());
        assert!(parse("fn usecase() -> integer { let usecase = 1\n usecase }").is_ok());
    }

    #[test]
    fn usecase_needs_a_name() {
        assert_eq!(parse("usecase { }").unwrap_err().code, "E0001");
    }

    #[test]
    fn infra_parses_with_kind_and_optional_description() {
        let items = parse("infra A \"d\" satisfies C { fn f() -> unit { } }\ninfra B satisfies C { }").unwrap();
        let crate::Item::Class(a) = &items[0] else { panic!() };
        assert_eq!((a.kind, a.description.as_deref()), (crate::DeclKind::Infra, Some("d")));
        let crate::Item::Class(b) = &items[1] else { panic!() };
        assert_eq!((b.kind, b.description.as_deref()), (crate::DeclKind::Infra, None));
    }

    #[test]
    fn infra_stays_a_legal_identifier() {
        assert!(parse("class C { fn infra(infra: text) -> text { infra } }").is_ok());
        assert!(parse("fn infra() -> integer { let infra = 1\n infra }").is_ok());
    }

    #[test]
    fn host_parses_and_keeps_identifiers_and_start_forms() {
        let items = parse("host A \"d\" { fn run() -> unit { } }\nclass C { fn host(host: text) -> text { host } }\ncomposition X { start A }\ncomposition Y { start A.b }").unwrap();
        let crate::Item::Class(a) = &items[0] else { panic!() };
        assert_eq!((a.kind, a.description.as_deref()), (crate::DeclKind::Host, Some("d")));
        let crate::Item::Application(x) = &items[2] else { panic!() };
        assert_eq!(x.start_fn().as_deref(), Some("A.run"));
        let crate::Item::Application(y) = &items[3] else { panic!() };
        assert_eq!(y.start_fn().as_deref(), Some("A.b"));
        let prog = crate::Program { files: vec![crate::SourceFile { name: "t.nrv".into(), items, external: false }] };
        let low = crate::lower(&prog);
        assert!(low.files[0].items.iter().any(|i| matches!(i, crate::Item::Fn(f) if f.name == "A.run")));
    }

    #[test]
    fn lowering_keeps_only_a_usecase_declaration() {
        let prog = crate::Program { files: vec![crate::SourceFile { name: "t.nrv".into(), items: parse("usecase A \"d\" { fn run() -> unit { } }\nclass B { fn f() -> unit { } }").unwrap(), external: false }] };
        let low = crate::lower(&prog);
        let classes = low.files[0].items.iter().filter(|i| matches!(i, crate::Item::Class(_))).count();
        assert_eq!(classes, 1);
    }
}

#[cfg(test)]
mod list_tests {
    fn parse(src: &str) -> Result<Vec<crate::Item>, nerva_diagnostics::Diagnostic> {
        let (toks, errs) = nerva_lexer::lex("t.nrv", src);
        assert!(errs.is_empty());
        crate::parse("t.nrv", toks)
    }

    #[test]
    fn list_literals_parse_and_indexing_is_refused() {
        for ok in ["fn f() -> List<integer> { [] }", "fn f() -> List<integer> { [1] }", "fn f() -> List<integer> { [1, 2 + 3,] }", "fn f() -> integer { count([[1], []]) }"] {
            assert!(parse(ok).is_ok(), "{ok}");
        }
        for bad in ["fn f() -> integer { [1,, 2] }", "fn f() -> integer { [1 2] }", "fn f() -> integer { [1 }"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let d = parse("fn f(xs: List<integer>) -> integer { xs[0] }").unwrap_err();
        assert_eq!(d.code, "E0001");
        assert!(format!("{d:?}").contains("get(xs, i)"), "{d:?}");
    }
}
