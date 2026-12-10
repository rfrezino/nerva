use super::*;

impl P {
    pub(super) fn cur(&self) -> &Token {
        &self.toks[self.p]
    }
    pub(super) fn pos(&self) -> Pos {
        Pos { line: self.cur().line, col: self.cur().col }
    }
    pub(super) fn bump(&mut self) {
        if self.p + 1 < self.toks.len() {
            self.p += 1;
        }
    }
    pub(super) fn sym(&self, s: &str) -> bool {
        matches!(&self.cur().tok, Tok::Sym(x) if *x == s)
    }
    pub(super) fn kw(&self, k: &str) -> bool {
        matches!(&self.cur().tok, Tok::Ident(x) if x == k)
    }
    pub(super) fn fail<T>(&self, want: &str) -> R<T> {
        let t = self.cur();
        let mut d = Diagnostic::error("E0001", &self.file, t.line, t.col, format!("expected {want}, found {}", show(&t.tok)));
        match &t.tok {
            Tok::Ident(k) if KEYWORDS.contains(&k.as_str()) && want == "a name" => {
                d = d.fix(format!("`{k}` is a reserved word and cannot be a name; pick another (reserved: {})", KEYWORDS.join(", ")));
            }
            Tok::Sym("{") if want == "an expression" => {
                d = d.fix("this position takes an expression, not a `{ ... }` block: a match arm is `pattern => expression`; put statements in a helper fn and call it");
            }
            _ => {}
        }
        Err(d)
    }
    pub(super) fn eat(&mut self, s: &str) -> bool {
        let hit = self.sym(s);
        if hit {
            self.bump();
        }
        hit
    }
    pub(super) fn want(&mut self, s: &str) -> R<Pos> {
        let pos = self.pos();
        if self.eat(s) { Ok(pos) } else { self.fail(&format!("`{s}`")) }
    }
    pub(super) fn want_kw(&mut self, k: &str) -> R<Pos> {
        let pos = self.pos();
        if self.kw(k) {
            self.bump();
            Ok(pos)
        } else {
            self.fail(&format!("`{k}`"))
        }
    }
    pub(super) fn name(&mut self) -> R<(String, Pos)> {
        let pos = self.pos();
        match &self.cur().tok {
            Tok::Ident(s) if !s.contains('.') && !KEYWORDS.contains(&s.as_str()) => {
                let s = s.clone();
                self.bump();
                Ok((s, pos))
            }
            _ => self.fail("a name"),
        }
    }
    /// Like `name`, but a dotted `alias.Name` is allowed: a versioned import's alias is rewritten away at load.
    pub(super) fn ref_name(&mut self) -> R<(String, Pos)> {
        let pos = self.pos();
        match &self.cur().tok {
            Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => {
                let s = s.clone();
                self.bump();
                Ok((s, pos))
            }
            _ => self.fail("a name"),
        }
    }
}
