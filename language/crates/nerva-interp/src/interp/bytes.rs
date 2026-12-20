//! `BytesOps` primitives (RFC-058): the `bytes` value is an immutable, shared sequence of octets. Anything that can fail
//! on bad input returns a `Result` with a message; nothing here panics.
use super::*;

fn arg_bytes<'a>(name: &str, a: &'a [Value], i: usize) -> Result<&'a Arc<Vec<u8>>, Ctl> {
    match a.get(i) {
        Some(Value::Bytes(b)) => Ok(b),
        _ => Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs bytes"))),
    }
}

fn arg_int(name: &str, a: &[Value], i: usize) -> Result<i64, Ctl> {
    match a.get(i) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs an integer"))),
    }
}

fn arg_text<'a>(name: &str, a: &'a [Value], i: usize) -> Result<&'a str, Ctl> {
    match a.get(i) {
        Some(Value::Str(s)) => Ok(s),
        _ => Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))),
    }
}

fn wrap(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => Value::OkV(Box::new(v)),
        Err(e) => Value::ErrV(Box::new(Value::Str(e))),
    }
}

/// `count` octets from `first`; a negative `first` counts as 0, a count that is 0 or less gives nothing, past the end gives the rest.
pub(super) fn slice(b: &[u8], first: i64, count: i64) -> Vec<u8> {
    let start = usize::try_from(first.max(0)).unwrap_or(usize::MAX).min(b.len());
    let len = usize::try_from(count.max(0)).unwrap_or(usize::MAX).min(b.len() - start);
    b[start..start + len].to_vec()
}

fn from_list(items: &[Value]) -> Result<Value, String> {
    let mut out = Vec::with_capacity(items.len());
    for (i, v) in items.iter().enumerate() {
        match v {
            Value::Int(n) if (0..=255).contains(n) => out.push(*n as u8),
            Value::Int(n) => return Err(format!("item {i} is {n}: a byte is 0 to 255")),
            _ => return Err(format!("item {i} is not an integer")),
        }
    }
    Ok(Value::Bytes(Arc::new(out)))
}

impl Interp<'_> {
    pub(super) fn bytes(&self, name: &str, a: &[Value]) -> R {
        Ok(match name {
            "std_bytes_from_text" => Value::Bytes(Arc::new(arg_text(name, a, 0)?.as_bytes().to_vec())),
            "std_bytes_to_text" => wrap(String::from_utf8(arg_bytes(name, a, 0)?.to_vec()).map(Value::Str).map_err(|e| format!("not valid UTF-8 at byte {}", e.utf8_error().valid_up_to()))),
            "std_bytes_length" => Value::Int(arg_bytes(name, a, 0)?.len() as i64),
            "std_bytes_get" => {
                let (b, i) = (arg_bytes(name, a, 0)?, arg_int(name, a, 1)?);
                match usize::try_from(i).ok().and_then(|i| b.get(i)) {
                    Some(x) => Value::SomeV(Box::new(Value::Int(i64::from(*x)))),
                    None => Value::NoneV,
                }
            }
            "std_bytes_slice" => Value::Bytes(Arc::new(slice(arg_bytes(name, a, 0)?, arg_int(name, a, 1)?, arg_int(name, a, 2)?))),
            "std_bytes_concat" => {
                let (x, y) = (arg_bytes(name, a, 0)?, arg_bytes(name, a, 1)?);
                Value::Bytes(Arc::new([x.as_slice(), y.as_slice()].concat()))
            }
            "std_bytes_from_list" => match a.first() {
                Some(Value::List(l)) => wrap(from_list(l)),
                _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs a list"))),
            },
            "std_bytes_to_list" => Value::list(arg_bytes(name, a, 0)?.iter().map(|b| Value::Int(i64::from(*b))).collect()),
            "std_bytes_hex" => Value::Str(hex::encode(arg_bytes(name, a, 0)?.as_slice())),
            "std_bytes_from_hex" => wrap(hex::decode(arg_text(name, a, 0)?).map(|b| Value::Bytes(Arc::new(b))).map_err(|e| e.to_string())),
            "std_bytes_base64" => Value::Str(encoding::base64_encode(arg_bytes(name, a, 0)?)),
            "std_bytes_from_base64" => wrap(encoding::base64_decode(arg_text(name, a, 0)?).map(|b| Value::Bytes(Arc::new(b)))),
            _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("unknown fn {name}"))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_clamps_like_a_list() {
        let b = [1u8, 2, 3, 4];
        assert_eq!(slice(&b, 1, 2), vec![2, 3]);
        assert_eq!(slice(&b, 3, 10), vec![4]);
        assert_eq!(slice(&b, 9, 1), Vec::<u8>::new());
        assert_eq!(slice(&b, -5, 2), vec![1, 2]);
        assert_eq!(slice(&b, 1, 0), Vec::<u8>::new());
        assert_eq!(slice(&b, 1, -3), Vec::<u8>::new());
        assert_eq!(slice(&b, 0, i64::MAX), vec![1, 2, 3, 4]);
    }

    #[test]
    fn from_list_refuses_a_value_that_is_not_a_byte() {
        assert!(from_list(&[Value::Int(0), Value::Int(255)]).is_ok());
        assert_eq!(from_list(&[Value::Int(1), Value::Int(256)]).unwrap_err(), "item 1 is 256: a byte is 0 to 255");
        assert_eq!(from_list(&[Value::Int(-1)]).unwrap_err(), "item 0 is -1: a byte is 0 to 255");
        assert_eq!(from_list(&[Value::Str("a".into())]).unwrap_err(), "item 0 is not an integer");
    }
}
