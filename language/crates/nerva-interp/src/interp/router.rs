//! `std_router_handle`: the runtime dispatches the route table and calls back into the interpreter for each handler.
use super::json::ty_of;
use super::*;

impl<'a> Interp<'a> {
    pub(super) fn router(&mut self, args: &[Value]) -> R {
        let fns = self.fns.clone();
        let sig = |h: &str| fns.get(h).map(|d| d.params.iter().map(|p| (p.name.clone(), ty_of(&p.ty))).collect::<Vec<_>>());
        let types = self.types.clone();
        let r = nerva_runtime::router::handle(&types, args, &sig, &mut |f, a| self.call(f, a).map_err(RtError::from));
        r.map_err(Ctl::from)
    }
}
