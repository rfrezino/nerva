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
        assert!(parse("fn private() -> integer { let private = 1\n private }").is_ok());
    }
}
