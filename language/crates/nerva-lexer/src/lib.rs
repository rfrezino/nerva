use nerva_diagnostics::Diagnostic;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Dec(String),
    Str(String),
    Sym(&'static str),
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    pub col: u32,
}

// Two-character symbols first so the longest match wins.
const SYMS: &[&str] = &[
    "==", "!=", "<=", ">=", "->", "=>", "&&", "||", "|", "!", ".", "(", ")", "{", "}", ",", ":", ";", "=", "<", ">", "+", "-", "*", "?",
];

#[derive(Debug, Clone)]
pub struct Comment {
    pub line: u32,
    pub text: String,
    /// Code precedes the comment on its line.
    pub trailing: bool,
}

struct Cur {
    cs: Vec<char>,
    i: usize,
    line: u32,
    col: u32,
}

impl Cur {
    fn peek(&self, n: usize) -> Option<char> {
        self.cs.get(self.i + n).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }
}

/// Dotted identifiers (`os.exec`) lex as one token so the checker can name ambient access.
pub fn lex(file: &str, src: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let (toks, errs, _) = lex_with_comments(file, src);
    (toks, errs)
}

/// Like `lex`, and also returns every `//` comment (the formatter keeps them).
pub fn lex_with_comments(file: &str, src: &str) -> (Vec<Token>, Vec<Diagnostic>, Vec<Comment>) {
    let mut comments = vec![];
    let mut cur = Cur { cs: src.chars().collect(), i: 0, line: 1, col: 1 };
    let (mut toks, mut errs) = (vec![], vec![]);
    while let Some(c) = cur.peek(0) {
        let (line, col) = (cur.line, cur.col);
        let mut push = |tok| toks.push(Token { tok, line, col });
        if c.is_whitespace() {
            cur.bump();
        } else if c == '/' && cur.peek(1) == Some('/') {
            let mut text = String::new();
            while let Some(c) = cur.peek(0).filter(|c| *c != '\n') {
                text.push(c);
                cur.bump();
            }
            let trailing = toks.last().is_some_and(|t: &Token| t.line == line);
            comments.push(Comment { line, text: text.trim_end().to_string(), trailing });
        } else if c.is_ascii_digit() {
            let mut s = String::new();
            while let Some(d) = cur.peek(0).filter(|d| d.is_ascii_digit()) {
                s.push(d);
                cur.bump();
            }
            if cur.peek(0) == Some('.') && cur.peek(1).is_some_and(|d| d.is_ascii_digit()) {
                s.push('.');
                cur.bump();
                while let Some(d) = cur.peek(0).filter(|d| d.is_ascii_digit()) {
                    s.push(d);
                    cur.bump();
                }
                push(Tok::Dec(s));
            } else {
                match s.parse() {
                    Ok(n) => push(Tok::Int(n)),
                    Err(_) => errs.push(Diagnostic::error("E0004", file, line, col, "integer literal too large")),
                }
            }
        } else if c.is_alphabetic() || c == '_' {
            let mut s = String::new();
            loop {
                while let Some(d) = cur.peek(0).filter(|d| d.is_alphanumeric() || *d == '_') {
                    s.push(d);
                    cur.bump();
                }
                if cur.peek(0) == Some('.') && cur.peek(1).is_some_and(|d| d.is_alphabetic() || d == '_') {
                    s.push('.');
                    cur.bump();
                } else {
                    break;
                }
            }
            push(Tok::Ident(s));
        } else if c == '"' && cur.peek(1) == Some('"') && cur.peek(2) == Some('"') {
            // `"""..."""`: raw text that may span lines; no escapes.
            for _ in 0..3 {
                cur.bump();
            }
            let mut s = String::new();
            loop {
                if cur.peek(0) == Some('"') && cur.peek(1) == Some('"') && cur.peek(2) == Some('"') {
                    for _ in 0..3 {
                        cur.bump();
                    }
                    push(Tok::Str(s));
                    break;
                }
                match cur.bump() {
                    None => {
                        errs.push(Diagnostic::error("E0002", file, line, col, "unterminated string literal"));
                        break;
                    }
                    Some(ch) => s.push(ch),
                }
            }
        } else if c == '"' {
            cur.bump();
            let mut s = String::new();
            loop {
                match cur.bump() {
                    None | Some('\n') => {
                        errs.push(Diagnostic::error("E0002", file, line, col, "unterminated string literal"));
                        break;
                    }
                    Some('"') => {
                        push(Tok::Str(s));
                        break;
                    }
                    Some('\\') => match cur.bump() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('r') => s.push('\r'),
                        Some(e) => s.push(e),
                        None => {}
                    },
                    Some(ch) => s.push(ch),
                }
            }
        } else if let Some(sym) = SYMS.iter().find(|s| s.chars().enumerate().all(|(k, ch)| cur.peek(k) == Some(ch))) {
            for _ in 0..sym.len() {
                cur.bump();
            }
            push(Tok::Sym(sym));
        } else {
            let mut d = Diagnostic::error("E0003", file, line, col, format!("unexpected character `{c}`"));
            if c == '[' || c == ']' {
                d = d.fix("Nerva has no list literals or `xs[i]`: take an item with `get(xs, i)` (an Option, unwrap with `match`); start a list from `split_words(\"\")` and `append(list, item)`");
            }
            errs.push(d);
            cur.bump();
        }
    }
    toks.push(Token { tok: Tok::Eof, line: cur.line, col: cur.col });
    (toks, errs, comments)
}
