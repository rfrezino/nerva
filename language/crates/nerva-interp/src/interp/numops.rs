//! Integer arithmetic that reports instead of wrapping (RFC-043 `NumOps`), and decimal parsing.
use super::*;

fn ok(v: Value) -> R {
    Ok(Value::OkV(Box::new(v)))
}
fn err(msg: &str) -> R {
    Ok(Value::ErrV(Box::new(Value::Str(msg.into()))))
}

fn ints(xs: &[Value]) -> Option<Vec<i64>> {
    xs.iter().map(|v| if let Value::Int(n) = v { Some(*n) } else { None }).collect()
}

impl<'a> Interp<'a> {
    pub(super) fn numops(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name}: wrong arguments"));
        let checked = |r: Option<i64>| match r {
            Some(n) => ok(Value::Int(n)),
            None => err("integer overflow"),
        };
        match (name, a) {
            ("std_clamp", [Value::Int(v), Value::Int(lo), Value::Int(hi)]) if lo <= hi => Ok(Value::Int((*v).clamp(*lo, *hi))),
            ("std_clamp", [Value::Int(_), Value::Int(_), Value::Int(_)]) => Err(Ctl::Fail(ErrorKind::Internal, "clamp: low is above high".into())),
            ("std_checked_add", [Value::Int(x), Value::Int(y)]) => checked(x.checked_add(*y)),
            ("std_checked_sub", [Value::Int(x), Value::Int(y)]) => checked(x.checked_sub(*y)),
            ("std_checked_div" | "std_checked_rem", [Value::Int(_), Value::Int(0)]) => err("division by zero"),
            ("std_checked_div", [Value::Int(x), Value::Int(y)]) => checked(x.checked_div(*y)),
            ("std_checked_rem", [Value::Int(x), Value::Int(y)]) => checked(x.checked_rem(*y)),
            ("std_div_euclid" | "std_rem_euclid", [Value::Int(_), Value::Int(0)]) => err("division by zero"),
            ("std_div_euclid", [Value::Int(x), Value::Int(y)]) => checked(x.checked_div_euclid(*y)),
            ("std_rem_euclid", [Value::Int(x), Value::Int(y)]) => checked(x.checked_rem_euclid(*y)),
            ("std_gcd", [Value::Int(x), Value::Int(y)]) => {
                let (mut p, mut q) = (x.unsigned_abs(), y.unsigned_abs());
                while q != 0 {
                    (p, q) = (q, p % q);
                }
                checked(i64::try_from(p).ok())
            }
            ("std_sum", [Value::List(xs)]) => match ints(xs) {
                Some(v) => checked(v.iter().try_fold(0i64, |acc, n| acc.checked_add(*n))),
                None => return Err(bad()),
            },
            ("std_min_of" | "std_max_of", [Value::List(xs)]) => match ints(xs) {
                Some(v) => Ok(match if name == "std_min_of" { v.iter().min() } else { v.iter().max() } {
                    Some(n) => Value::SomeV(Box::new(Value::Int(*n))),
                    None => Value::NoneV,
                }),
                None => return Err(bad()),
            },
            ("std_sum_decimal" | "std_min_decimal" | "std_max_decimal", [Value::List(xs)]) => {
                let mut acc: Option<Value> = if name == "std_sum_decimal" { Some(Value::Dec(0, 0)) } else { None };
                for x in xs.iter() {
                    let Value::Dec(m, sc) = x else { return Err(bad()) };
                    acc = Some(match (&acc, name) {
                        (None, _) => x.clone(),
                        (Some(a), "std_sum_decimal") => match crate::ops::binary(BinOp::Add, a.clone(), x.clone()) {
                            Ok(v) => v,
                            Err(_) => return err("decimal overflow"),
                        },
                        (Some(Value::Dec(am, asc)), _) => {
                            let o = crate::ops::dec_cmp((*m, *sc), (*am, *asc)).ok_or_else(|| Ctl::Fail(ErrorKind::Overflow, "decimal overflow".into()))?;
                            let take = if name == "std_min_decimal" { o.is_lt() } else { o.is_gt() };
                            if take { x.clone() } else { Value::Dec(*am, *asc) }
                        }
                        _ => return Err(bad()),
                    });
                }
                if name == "std_sum_decimal" { ok(acc.unwrap_or(Value::Dec(0, 0))) } else { Ok(acc.map_or(Value::NoneV, |v| Value::SomeV(Box::new(v)))) }
            }
            ("std_sign", [Value::Int(x)]) => Ok(Value::Int(x.signum())),
            ("std_isqrt", [Value::Int(x)]) if *x < 0 => err("the square root of a negative number"),
            ("std_isqrt", [Value::Int(x)]) => {
                let mut r = (*x as f64).sqrt() as i128;
                while r * r > i128::from(*x) {
                    r -= 1;
                }
                while (r + 1) * (r + 1) <= i128::from(*x) {
                    r += 1;
                }
                ok(Value::Int(r as i64))
            }
            ("std_lcm", [Value::Int(x), Value::Int(y)]) => {
                let (mut p, mut q) = (x.unsigned_abs(), y.unsigned_abs());
                if p == 0 || q == 0 {
                    return ok(Value::Int(0));
                }
                let (a, b) = (p, q);
                while q != 0 {
                    (p, q) = (q, p % q);
                }
                checked(i64::try_from(a / p).ok().and_then(|a| a.checked_mul(i64::try_from(b).ok()?)))
            }
            ("std_checked_mul", [Value::Int(x), Value::Int(y)]) => checked(x.checked_mul(*y)),
            ("std_pow", [Value::Int(x), Value::Int(e)]) => match u32::try_from(*e) {
                Ok(e) => checked(x.checked_pow(e)),
                Err(_) => err("the exponent must be 0 or more"),
            },
            ("std_saturating_add", [Value::Int(x), Value::Int(y)]) => Ok(Value::Int(x.saturating_add(*y))),
            ("std_saturating_sub", [Value::Int(x), Value::Int(y)]) => Ok(Value::Int(x.saturating_sub(*y))),
            ("std_parse_decimal", [Value::Str(t)]) => match super::json::parse_decimal(t) {
                Some(d) => ok(d),
                None => err(&format!("`{t}` is not a decimal")),
            },
            _ => Err(bad()),
        }
    }
}
