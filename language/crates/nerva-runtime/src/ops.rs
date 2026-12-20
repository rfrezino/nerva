//! The binary operators on values, shared by the interpreter and generated programs. `And`, `Or` and `??` short-circuit, so
//! the caller evaluates them; everything else comes here.
use crate::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

fn dec_op(op: Op, a: (i128, u32), b: (i128, u32)) -> R {
    let ovf = || RtError::new(ErrorKind::Overflow, "decimal overflow".into());
    Ok(match op {
        Op::Mul => dec_norm(a.0.checked_mul(b.0).ok_or_else(ovf)?, a.1 + b.1),
        _ => {
            let (x, y, s) = crate::dec_align(a, b).ok_or_else(ovf)?;
            match op {
                Op::Add => dec_norm(x.checked_add(y).ok_or_else(ovf)?, s),
                Op::Sub => dec_norm(x.checked_sub(y).ok_or_else(ovf)?, s),
                Op::Lt => Value::Bool(x < y),
                Op::Gt => Value::Bool(x > y),
                Op::Le => Value::Bool(x <= y),
                Op::Ge => Value::Bool(x >= y),
                _ => return Err(RtError::new(ErrorKind::Internal, "bad operands".into())),
            }
        }
    })
}

pub fn binary(op: Op, l: Value, r: Value) -> R {
    if let (Value::Dec(a, sa), Value::Dec(b, sb)) = (&l, &r) {
        if !matches!(op, Op::Eq | Op::Ne) {
            return dec_op(op, (*a, *sa), (*b, *sb));
        }
    }
    use Value::*;
    let ovf = || RtError::new(ErrorKind::Overflow, "integer overflow".into());
    Ok(match (op, l, r) {
        (Op::Add, Int(a), Int(b)) => Int(a.checked_add(b).ok_or_else(ovf)?),
        (Op::Add, Str(a), Str(b)) => Str(a + &b),
        (Op::Sub, Int(a), Int(b)) => Int(a.checked_sub(b).ok_or_else(ovf)?),
        (Op::Mul, Int(a), Int(b)) => Int(a.checked_mul(b).ok_or_else(ovf)?),
        (Op::Eq, a, b) => Bool(a == b),
        (Op::Ne, a, b) => Bool(a != b),
        (Op::Lt, Int(a), Int(b)) => Bool(a < b),
        (Op::Gt, Int(a), Int(b)) => Bool(a > b),
        (Op::Le, Int(a), Int(b)) => Bool(a <= b),
        (Op::Ge, Int(a), Int(b)) => Bool(a >= b),
        _ => return Err(RtError::new(ErrorKind::Internal, "bad operands".into())),
    })
}
