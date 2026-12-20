use crate::ast::*;
use nerva_diagnostics::Diagnostic;
use nerva_lexer::{Tok, Token};

mod block;
mod cursor;
mod decls;
mod expr;
mod pat;

pub const KEYWORDS: &[&str] =
    &["fn", "type", "test", "let", "bind", "assert", "match", "if", "else", "needs", "true", "false", "for", "in", "import", "contract", "class", "satisfies", "spawn", "with", "unsafe", "extern", "return", "var", "continue", "break"];

type R<T> = Result<T, Diagnostic>;

struct P {
    toks: Vec<Token>,
    p: usize,
    file: String,
    /// True while parsing a function body: `return` leaves that function.
    ret_ok: bool,
    tparams: Vec<String>, // type parameters of the function header just parsed (RFC-059)
    loops: usize, // how many `for` bodies enclose the code being parsed (0 inside a `scope`)
    /// The class whose body is being parsed: `self.f` in a function without `self` names its own function.
    cur_class: Option<String>,
    self_sites: Vec<Pos>,
    /// True while parsing a function without a `self` parameter: there `self.f` names the class's own function.
    static_fn: bool,
}

fn show(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Int(n) => format!("`{n}`"),
        Tok::Dec(d) => format!("`{d}`"),
        Tok::Str(_) => "a string".into(),
        Tok::Sym(s) => format!("`{s}`"),
        Tok::Eof => "end of input".into(),
    }
}

/// Parses one file. Stops at the first syntax error (E0001): one canonical error beats cascades.
pub fn parse(file: &str, toks: Vec<Token>) -> R<Vec<Item>> {
    let mut p = P { toks, p: 0, file: file.into(), ret_ok: false, tparams: vec![], loops: 0, cur_class: None, self_sites: vec![], static_fn: false };
    let mut items = vec![];
    while !matches!(p.cur().tok, Tok::Eof) {
        items.push(if p.kw("import") {
            p.import_decl()?
        } else if p.kw("contract") {
            p.contract_decl()?
        } else if p.kw("class") || p.kw("usecase") || p.kw("infra") || p.kw("host") {
            p.class_decl()?
        } else if p.kw("composition") {
            p.app_decl()?
        } else if p.kw("type") {
            p.type_decl()?
        } else if p.kw("fn") {
            p.fn_decl()?
        } else if p.kw("test") {
            if matches!(&p.toks[p.p + 1].tok, Tok::Ident(s) if s == "for") {
                p.test_for_decl()?
            } else {
                p.test_decl()?
            }
        } else {
            return p.fail("`import`, `type`, `class`, `usecase`, `infra`, `host`, `test`, `contract` or `composition`");
        });
    }
    Ok(items)
}
