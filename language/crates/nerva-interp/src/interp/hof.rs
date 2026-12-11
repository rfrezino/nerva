use super::*;

impl<'a> Interp<'a> {
    /// `map|filter|all|any(xs, Class.fn)` and `fold(xs, init, Class.fn)` (a left fold; the callback takes `(acc, elem)`): the
    /// checker guarantees a list and a function name of the right arity.
    /// `all` and `any` stop at the first element that decides the result.
    pub(super) fn hof(&mut self, name: &str, args: &[Value]) -> R {
        if name == "fold" {
            let (Value::List(items), Value::Str(f)) = (&args[0], &args[2]) else {
                return Err(Ctl::Fail(ErrorKind::Internal, "fold needs a list, a start value and a function name".into()));
            };
            return items.iter().try_fold(args[1].clone(), |acc, item| self.call(f, vec![acc, item.clone()]));
        }
        let (Value::List(items), Value::Str(f)) = (&args[0], &args[1]) else {
            return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs a list and a function name")));
        };
        let mut out = vec![];
        for item in items.iter() {
            let r = self.call(f, vec![item.clone()])?;
            match (name, r) {
                ("map", v) => out.push(v),
                ("filter", Value::Bool(true)) => out.push(item.clone()),
                ("filter", _) => {}
                ("all", Value::Bool(false)) => return Ok(Value::Bool(false)),
                ("any", Value::Bool(true)) => return Ok(Value::Bool(true)),
                _ => {}
            }
        }
        Ok(match name {
            "all" => Value::Bool(true),
            "any" => Value::Bool(false),
            _ => Value::list(out),
        })
    }
}
