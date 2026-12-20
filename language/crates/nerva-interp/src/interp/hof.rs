use super::*;

impl<'a> Interp<'a> {
    /// The built-ins that take a function name: the runtime runs them and calls back into the interpreter.
    pub(super) fn hof(&mut self, name: &str, args: &[Value]) -> R {
        nerva_runtime::hof::call(name, args, &mut |f, a| self.call(f, a).map_err(RtError::from)).map_err(Ctl::from)
    }

    pub(super) fn index_of(&self, args: &[Value]) -> R {
        nerva_runtime::hof::index_of(args).map_err(Ctl::from)
    }
}
