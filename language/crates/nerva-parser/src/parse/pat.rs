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
        let (name, _) = self.name()?;
        if name == "_" {
            return Ok(Pat::Wild);
        }
        let binding = if self.eat("(") {
            let b = self.pat_in(true)?;
            self.want(")")?;
            Some(Box::new(b))
        } else {
            None
        };
        if inner && binding.is_none() && name.starts_with(|c: char| c.is_lowercase()) {
            return Ok(Pat::Var { name });
        }
        Ok(Pat::Ctor { name, binding })
    }
}
