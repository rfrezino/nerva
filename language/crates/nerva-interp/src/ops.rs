use crate::value::*;
use nerva_parser::*;

pub(crate) use nerva_runtime::{dec_cmp, dec_norm};

pub(crate) fn binary(op: BinOp, l: Value, r: Value) -> R {
    use nerva_runtime::ops::Op;
    let op = match op {
        BinOp::Add => Op::Add,
        BinOp::Sub => Op::Sub,
        BinOp::Mul => Op::Mul,
        BinOp::Eq => Op::Eq,
        BinOp::Ne => Op::Ne,
        BinOp::Lt => Op::Lt,
        BinOp::Gt => Op::Gt,
        BinOp::Le => Op::Le,
        BinOp::Ge => Op::Ge,
        _ => return Err(Ctl::Fail(ErrorKind::Internal, "bad operands".into())),
    };
    nerva_runtime::ops::binary(op, l, r).map_err(Ctl::from)
}
