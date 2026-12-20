//! Typed JSON (RFC-043): `to_json(v)`, `from_json(raw, T)`, `from_json_list(raw, T)`.
//! Strict: a duplicate key, an unknown field, a missing non-Option field or a wrong type is an `Err` naming the path.
//! Records encode in declaration order, enums as their variant name, `Option` as null, aliases as their inner type.
use super::*;

use nerva_runtime::jsontypes::Ty;

/// A type as the runtime's typed JSON decoder takes it.
pub(crate) fn ty_of(t: &TypeRef) -> Ty {
    Ty { name: t.name.clone(), args: t.args.iter().map(ty_of).collect() }
}

fn bad(msg: impl Into<String>) -> Ctl {
    Ctl::Fail(ErrorKind::Internal, msg.into())
}

impl<'a> Interp<'a> {
    pub(super) fn json(&mut self, name: &str, args: &[Value]) -> R {
        if name == "std_to_json" {
            return Ok(Value::Str(self.encode(&args[0])?));
        }
        let (Value::Str(raw), Value::Str(ty)) = (&args[0], &args[1]) else { return Err(bad(format!("{name} needs text and a type name"))) };
        Ok(self.types.from_json(name, raw, ty))
    }

    fn encode(&self, v: &Value) -> Result<String, Ctl> {
        nerva_runtime::jsonops::encode(v, &|n| self.variants.contains(n)).map_err(Ctl::from)
    }
}

#[cfg(test)]
mod tests {
    use nerva_runtime::jsonval::parse;

    #[test]
    fn strict_parse_refuses_duplicates() {
        assert!(parse(r#"{"a":1,"a":2}"#).is_err());
        assert!(parse(r#"{"a":1}"#).is_ok());
    }
}
