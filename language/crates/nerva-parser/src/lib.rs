//! Nerva parser: tokens to AST (`ast`), one syntax error at a time (`parse`), class lowering (`lower`).

mod ast;
mod lower;
mod parse;
mod render;
mod visit;

pub use ast::*;
pub use lower::lower;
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
