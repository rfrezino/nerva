use super::*;

impl P {
    pub(super) fn pat(&mut self) -> R<Pat> {
        self.pat_in(false)
    }

    /// `inner` patterns (inside a constructor) may also be a bare lowercase name that binds the value.
    pub(super) fn pat_in(&mut self, inner: bool) -> R<Pat> {
        if self.kw("true") || self.kw("false") {
            let value = self.kw("true");
            self.bump();
            return Ok(Pat::Bool { value });
        }
        match self.cur().tok.clone() {
            Tok::Int(value) => {
                self.bump();
                return Ok(Pat::Int { value });
            }
            Tok::Str(value) => {
                self.bump();
                return Ok(Pat::Str { value });
            }
            Tok::Sym("-") => {
                self.bump();
                let Tok::Int(value) = self.cur().tok.clone() else { return self.fail("an integer after `-`") };
                self.bump();
                return Ok(Pat::Int { value: -value });
            }
            _ => {}
        }
        let (name, npos) = self.name()?;
        if name == "_" {
            return Ok(Pat::Wild);
        }
        let binding = if self.eat("(") {
            let mut items = vec![self.pat_in(true)?];
            while self.eat(",") {
                items.push(self.pat_in(true)?);
            }
            self.want(")")?;
            Some(Box::new(if items.len() == 1 { items.remove(0) } else { Pat::Tuple { items } }))
        } else {
            None
        };
        if inner && binding.is_none() && name.starts_with(|c: char| c.is_lowercase()) {
            return Ok(Pat::Var { name, pos: npos });
        }
        Ok(Pat::Ctor { name, binding, pos: npos })
    }
}
