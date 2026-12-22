// 線形代数（固有値分解などは段階 2 で faer を使って足す）。

use super::{Builtin, array, arity, one};
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::ops;
use crate::value::{Array, Value};

pub(super) const TABLE: &[(&str, Builtin)] = &[("inv", inv), ("det", det), ("trace", trace), ("kron", kron)];

fn inv(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("inv", &args, 1, 1)?;
    let mut warnings = Vec::new();
    let result = ops::inverse(array(&args, 0)?, &mut warnings);
    warnings.into_iter().for_each(|w| interp.warn(w));
    one(result?)
}

fn det(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("det", &args, 1, 1)?;
    let a = array(&args, 0)?;
    if !a.is_square() {
        bail!("行列式は正方行列にだけ求められます（{}）。", a.size_text());
    }
    one(Array::scalar(ops::lu(a).det()))
}

fn trace(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("trace", &args, 1, 1)?;
    let a = array(&args, 0)?;
    if !a.is_square() {
        bail!("トレースは正方行列にだけ求められます（{}）。", a.size_text());
    }
    one(Array::scalar((0..a.rows).map(|i| a.get(i, i)).sum()))
}

fn kron(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("kron", &args, 2, 2)?;
    let (a, b) = (array(&args, 0)?, array(&args, 1)?);
    let (rows, cols) = (a.rows * b.rows, a.cols * b.cols);
    let mut data = Vec::with_capacity(rows * cols);
    for c in 0..cols {
        for r in 0..rows {
            data.push(a.get(r / b.rows, c / b.cols) * b.get(r % b.rows, c % b.cols));
        }
    }
    one(Array::num(rows, cols, data))
}
