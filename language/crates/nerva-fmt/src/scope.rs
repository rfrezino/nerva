use nerva_diagnostics::Diagnostic;
use nerva_lexer::{lex_with_comments, Tok};
use nerva_parser::*;

/// E0621: a comment on its own line belongs inside a scope: anywhere in a function or test body, or in the leading
/// lines right after the `{` of a class, contract, record, composition or `test for` block. A comment above a
/// declaration or between members is outside every scope. A comment trailing code on its line is always fine.
pub fn comment_scope(file: &str, src: &str) -> Vec<Diagnostic> {
    let (toks, errs, comments) = lex_with_comments(file, src);
    if !errs.is_empty() {
        return vec![];
    }
    let Ok(items) = nerva_parser::parse(file, toks.clone()) else { return vec![] };
    let mut bodies: Vec<(u32, u32)> = vec![];
    let mut body = |b: &Block| bodies.push((b.pos.line, b.end.line));
    for item in &items {
        match item {
            Item::Fn(d) => body(&d.body),
            Item::Test(t) => body(&t.body),
            Item::TestFor(t) => {
                t.setup.iter().for_each(&mut body);
                t.tests.iter().for_each(|c| body(&c.body));
            }
            Item::Class(c) => {
                for m in &c.members {
                    match m {
                        Member::Fn(d) => body(&d.body),
                        Member::Test(t) => body(&t.body),
                        Member::Field(_) => {}
                    }
                }
            }
            _ => {}
        }
    }
    comments
        .iter()
        .filter(|c| !c.trailing)
        .filter(|c| !bodies.iter().any(|&(from, to)| c.line >= from && c.line <= to))
        .filter(|c| !toks.iter().rev().find(|t| t.line < c.line).is_some_and(|t| matches!(t.tok, Tok::Sym("{"))))
        .map(|c| {
            Diagnostic::error("E0621", file, c.line, 1, "comment outside a scope: a comment lives inside the function it describes, or right after the `{` of its class")
                .fix("move it inside the function body, or to the first lines after the `{` of the class (or delete it: the name, the description and the types should say it)")
        })
        .collect()
}
