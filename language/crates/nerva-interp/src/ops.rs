use crate::value::*;
use nerva_parser::*;

pub(crate) fn dec_norm(mut m: i128, mut s: u32) -> Value {
    while s > 0 && m % 10 == 0 {
        m /= 10;
        s -= 1;
    }
    Value::Dec(m, s)
}

/// Brings two decimals to the same number of places; None on overflow.
fn dec_align(a: (i128, u32), b: (i128, u32)) -> Option<(i128, i128, u32)> {
    let s = a.1.max(b.1);
    Some((a.0.checked_mul(10i128.checked_pow(s - a.1)?)?, b.0.checked_mul(10i128.checked_pow(s - b.1)?)?, s))
}

/// Orders two decimals of any scale; None when aligning them would overflow.
pub(crate) fn dec_cmp(a: (i128, u32), b: (i128, u32)) -> Option<std::cmp::Ordering> {
    dec_align(a, b).map(|(x, y, _)| x.cmp(&y))
}

fn dec_op(op: BinOp, a: (i128, u32), b: (i128, u32)) -> R {
    let ovf = || Ctl::Fail(ErrorKind::Overflow, "decimal overflow".into());
    Ok(match op {
        BinOp::Mul => dec_norm(a.0.checked_mul(b.0).ok_or_else(ovf)?, a.1 + b.1),
        _ => {
            let (x, y, s) = dec_align(a, b).ok_or_else(ovf)?;
            match op {
                BinOp::Add => dec_norm(x.checked_add(y).ok_or_else(ovf)?, s),
                BinOp::Sub => dec_norm(x.checked_sub(y).ok_or_else(ovf)?, s),
                BinOp::Lt => Value::Bool(x < y),
                BinOp::Gt => Value::Bool(x > y),
                BinOp::Le => Value::Bool(x <= y),
                BinOp::Ge => Value::Bool(x >= y),
                _ => return Err(Ctl::Fail(ErrorKind::Internal, "bad operands".into())),
            }
        }
    })
}

pub(crate) fn binary(op: BinOp, l: Value, r: Value) -> R {
    if let (Value::Dec(a, sa), Value::Dec(b, sb)) = (&l, &r) {
        if !matches!(op, BinOp::Eq | BinOp::Ne) {
            return dec_op(op, (*a, *sa), (*b, *sb));
        }
    }
    use Value::*;
    let ovf = || Ctl::Fail(ErrorKind::Overflow, "integer overflow".into());
    Ok(match (op, l, r) {
        (BinOp::Add, Int(a), Int(b)) => Int(a.checked_add(b).ok_or_else(ovf)?),
        (BinOp::Add, Str(a), Str(b)) => Str(a + &b),
        (BinOp::Sub, Int(a), Int(b)) => Int(a.checked_sub(b).ok_or_else(ovf)?),
        (BinOp::Mul, Int(a), Int(b)) => Int(a.checked_mul(b).ok_or_else(ovf)?),
        (BinOp::Eq, a, b) => Bool(a == b),
        (BinOp::Ne, a, b) => Bool(a != b),
        (BinOp::Lt, Int(a), Int(b)) => Bool(a < b),
        (BinOp::Gt, Int(a), Int(b)) => Bool(a > b),
        (BinOp::Le, Int(a), Int(b)) => Bool(a <= b),
        (BinOp::Ge, Int(a), Int(b)) => Bool(a >= b),
        _ => return Err(Ctl::Fail(ErrorKind::Internal, "bad operands".into())),
    })
}
