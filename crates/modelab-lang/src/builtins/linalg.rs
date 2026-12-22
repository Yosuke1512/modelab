// 線形代数の組み込み関数。分解は faer で計算する（crate::linalg）。

use super::{Builtin, array, arity, is_text, number, one, text};
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::linalg;
use crate::ops;
use crate::value::{Array, C64, Value};

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("inv", inv),
    ("det", det),
    ("trace", trace),
    ("kron", kron),
    ("eig", eig),
    ("svd", svd),
    ("rank", rank),
    ("norm", norm),
    ("null", null),
    ("pinv", pinv),
    ("lu", lu),
    ("qr", qr),
    ("chol", chol),
    ("expm", expm),
];

fn square(name: &str, a: &Array) -> Result<()> {
    if !a.is_square() {
        bail!("「{name}」は正方行列にだけ使えます（{}）。", a.size_text());
    }
    Ok(())
}

fn finite(name: &str, a: &Array) -> Result<()> {
    if a.data.iter().chain(a.imag.iter().flatten()).any(|x| !x.is_finite()) {
        bail!("「{name}」には Inf や NaN を含む行列は使えません。");
    }
    Ok(())
}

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
    square("det", a)?;
    if a.is_complex() {
        return one(Array::complex_scalar(linalg::determinant(a)));
    }
    one(Array::scalar(ops::lu(a).det()))
}

fn trace(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("trace", &args, 1, 1)?;
    let a = array(&args, 0)?;
    square("trace", a)?;
    one(Array::complex_scalar((0..a.rows).map(|i| a.get_c(i, i)).sum()))
}

fn kron(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("kron", &args, 2, 2)?;
    let (a, b) = (array(&args, 0)?, array(&args, 1)?);
    let (rows, cols) = (a.rows * b.rows, a.cols * b.cols);
    let mut values = Vec::with_capacity(rows * cols);
    for c in 0..cols {
        for r in 0..rows {
            values.push(a.get_c(r / b.rows, c / b.cols) * b.get_c(r % b.rows, c % b.cols));
        }
    }
    one(Array::from_complex(rows, cols, values))
}

// 列ごとに長さ 1 にそろえる（固有ベクトル）
fn normalize_columns(v: &Array) -> Array {
    let mut values = v.complex_values();
    for c in 0..v.cols {
        let column = &mut values[c * v.rows..(c + 1) * v.rows];
        let norm = column.iter().map(|z| z.norm_sqr()).sum::<f64>().sqrt();
        if norm > 0.0 {
            column.iter_mut().for_each(|z| *z /= norm);
        }
    }
    Array::from_complex(v.rows, v.cols, values)
}

fn diagonal(values: &[C64]) -> Array {
    let n = values.len();
    let mut d = vec![C64::new(0.0, 0.0); n * n];
    for (i, &z) in values.iter().enumerate() {
        d[i * n + i] = z;
    }
    Array::from_complex(n, n, d)
}

// e = eig(A)、[V, D] = eig(A)
fn eig(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("eig", &args, 1, 1)?;
    let a = array(&args, 0)?;
    let (values, vectors) = linalg::eig(a, nargout >= 2)?;
    if nargout < 2 {
        let n = values.len();
        return one(Array::from_complex(n, 1, values));
    }
    let v = normalize_columns(&vectors.expect("固有ベクトルを求めた"));
    Ok(vec![v.into(), diagonal(&values).into()])
}

// 'econ' か 0 なら経済サイズ
fn economy(arg: Option<&Value>) -> Result<bool> {
    match arg {
        None => Ok(false),
        Some(v) if is_text(v) => match text(v, "")?.as_str() {
            "econ" | "0" => Ok(true),
            other => bail!("「{other}」は使えません（'econ' か 0）。"),
        },
        Some(v) => Ok(number(v.array()?, "経済サイズの指定")? == 0.0),
    }
}

// s = svd(A)、[U, S, V] = svd(A)、svd(A, 'econ')
fn svd(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("svd", &args, 1, 2)?;
    let a = array(&args, 0)?;
    finite("svd", a)?;
    if nargout < 2 {
        let s = linalg::singular_values(a)?;
        let n = s.len();
        return one(Array::num(n, 1, s));
    }
    let (u, s, v) = linalg::svd(a, economy(args.get(1))?)?;
    Ok(vec![u.into(), s.into(), v.into()])
}

// 既定の許容誤差 max(size(A))·eps(最大の特異値)
fn default_tolerance(a: &Array, s: &[f64]) -> f64 {
    let largest = s.first().copied().unwrap_or(0.0);
    a.rows.max(a.cols) as f64 * spacing(largest)
}

fn spacing(x: f64) -> f64 {
    let x = x.abs();
    if x == 0.0 { f64::from_bits(1) } else { f64::from_bits(x.to_bits() + 1) - x }
}

fn tolerance_arg(args: &[Value], k: usize, a: &Array, s: &[f64]) -> Result<f64> {
    match args.get(k) {
        Some(t) => number(t.array()?, "許容誤差"),
        None => Ok(default_tolerance(a, s)),
    }
}

fn rank(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("rank", &args, 1, 2)?;
    let a = array(&args, 0)?;
    finite("rank", a)?;
    let s = linalg::singular_values(a)?;
    let tol = tolerance_arg(&args, 1, a, &s)?;
    one(Array::scalar(s.iter().filter(|&&x| x > tol).count() as f64))
}

// norm(v, p)、norm(A, p)。p は 1、2（既定）、Inf、-Inf、'fro'、ベクトルなら任意の正の数
fn norm(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("norm", &args, 1, 2)?;
    let a = array(&args, 0)?;
    let p = match args.get(1) {
        None => 2.0,
        Some(v) if is_text(v) => match text(v, "")?.to_lowercase().as_str() {
            "fro" => -2.5,
            "inf" => f64::INFINITY,
            other => bail!("norm の「{other}」は使えません（1、2、Inf、'fro'）。"),
        },
        Some(v) => number(v.array()?, "norm の種類")?,
    };
    let abs: Vec<f64> = a.complex_values().iter().map(|z| z.norm()).collect();
    let frobenius = || abs.iter().map(|x| x * x).sum::<f64>().sqrt();
    if a.is_empty() {
        return one(Array::scalar(0.0));
    }
    let result = if p == -2.5 {
        frobenius()
    } else if a.is_vector() {
        if p == f64::INFINITY {
            abs.iter().copied().fold(0.0, f64::max)
        } else if p == f64::NEG_INFINITY {
            abs.iter().copied().fold(f64::INFINITY, f64::min)
        } else if p == 2.0 {
            frobenius()
        } else if p > 0.0 {
            abs.iter().map(|v| v.powf(p)).sum::<f64>().powf(1.0 / p)
        } else {
            bail!("ベクトルの norm の種類は正の数か Inf にしてください。");
        }
    } else if p == 1.0 {
        // 列の絶対値の和の最大
        (0..a.cols).map(|c| (0..a.rows).map(|r| abs[c * a.rows + r]).sum::<f64>()).fold(0.0, f64::max)
    } else if p == f64::INFINITY {
        // 行の絶対値の和の最大
        (0..a.rows).map(|r| (0..a.cols).map(|c| abs[c * a.rows + r]).sum::<f64>()).fold(0.0, f64::max)
    } else if p == 2.0 {
        finite("norm", a)?;
        linalg::singular_values(a)?.first().copied().unwrap_or(0.0)
    } else {
        bail!("行列の norm の種類は 1、2、Inf、'fro' にしてください。");
    };
    one(Array::scalar(result))
}

// 零空間の正規直交基底（特異値分解の V の、特異値が許容誤差以下の列）
fn null(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("null", &args, 1, 1)?;
    let a = array(&args, 0)?;
    finite("null", a)?;
    let (_, s, v) = linalg::svd(a, false)?;
    let k = a.rows.min(a.cols);
    let singular: Vec<f64> = (0..k).map(|i| s.data[i * s.rows + i]).collect();
    let tol = default_tolerance(a, &singular);
    let rank = singular.iter().filter(|&&x| x > tol).count();
    let n = a.cols;
    let idx: Vec<usize> = (rank * n..n * n).collect();
    one(v.gather(n, n - rank, &idx))
}

// 擬似逆行列 V S⁺ U'
fn pinv(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("pinv", &args, 1, 2)?;
    let a = array(&args, 0)?;
    finite("pinv", a)?;
    let (u, s, v) = linalg::svd(a, true)?;
    let k = s.rows;
    let singular: Vec<f64> = (0..k).map(|i| s.data[i * k + i]).collect();
    let tol = tolerance_arg(&args, 1, a, &singular)?;
    let mut s_plus = Array::zeros(k, k);
    for (i, &x) in singular.iter().enumerate() {
        if x > tol {
            s_plus.data[i * k + i] = 1.0 / x;
        }
    }
    one(ops::matmul(&ops::matmul(&v, &s_plus)?, &u.ctranspose())?)
}

// [L, U] = lu(A)（L は行を入れ替えた下三角）、[L, U, P] = lu(A)（P A = L U）
fn lu(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("lu", &args, 1, 1)?;
    let a = array(&args, 0)?;
    square("lu", a)?;
    let (l, u, p) = linalg::lu(a);
    match nargout {
        0 | 1 => {
            // L と U を 1 つの行列にまとめたもの（L の対角の 1 は省く）
            let combined = ops::binary(crate::ast::BinOp::Add, &ops::binary(crate::ast::BinOp::Sub, &l, &ops::identity(a.rows), &mut Vec::new())?, &u, &mut Vec::new())?;
            one(combined)
        }
        2 => Ok(vec![ops::matmul(&p.transpose(), &l)?.into(), u.into()]),
        _ => Ok(vec![l.into(), u.into(), p.into()]),
    }
}

// [Q, R] = qr(A)、qr(A, 'econ')。出力が 1 つなら R
fn qr(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("qr", &args, 1, 2)?;
    let a = array(&args, 0)?;
    finite("qr", a)?;
    let (q, r) = linalg::qr(a, economy(args.get(1))?);
    if nargout < 2 {
        return one(r);
    }
    Ok(vec![q.into(), r.into()])
}

// R = chol(A)（A = R' R、R は上三角）、[R, p] = chol(A)（正定値でなければ p > 0）
fn chol(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("chol", &args, 1, 1)?;
    let a = array(&args, 0)?;
    square("chol", a)?;
    match linalg::chol(a) {
        Some(r) if nargout >= 2 => Ok(vec![r.into(), Array::scalar(0.0).into()]),
        Some(r) => one(r),
        None if nargout >= 2 => Ok(vec![Array::empty().into(), Array::scalar(1.0).into()]),
        None => bail!("行列が正定値ではないので、コレスキー分解できません。"),
    }
}

// 行列の指数関数。スケーリングと 2 乗と、6 次のパデ近似（Moler & Van Loan）
fn expm(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("expm", &args, 1, 1)?;
    let a = array(&args, 0)?;
    square("expm", a)?;
    finite("expm", a)?;
    let n = a.rows;
    if n == 0 {
        return one(Array::empty());
    }
    use crate::ast::BinOp::{Add, ElemMul, Sub};
    let w = &mut Vec::new();
    let row_sum_max = (0..n).map(|r| (0..n).map(|c| a.get_c(r, c).norm()).sum::<f64>()).fold(0.0, f64::max);
    // ‖A/2^s‖ ≤ 1/2 になるように
    let s = if row_sum_max > 0.0 { (row_sum_max.log2().floor() as i32 + 2).max(0) } else { 0 };
    let scaled = ops::binary(ElemMul, a, &Array::scalar(0.5_f64.powi(s)), w)?;
    let identity = ops::identity(n);
    let q = 6;
    let mut c = 0.5;
    let mut x = scaled.clone();
    let mut e = ops::binary(Add, &identity, &ops::binary(ElemMul, &scaled, &Array::scalar(c), w)?, w)?;
    let mut d = ops::binary(Sub, &identity, &ops::binary(ElemMul, &scaled, &Array::scalar(c), w)?, w)?;
    let mut positive = true;
    for k in 2..=q {
        c = c * f64::from(q - k + 1) / f64::from(k * (2 * q - k + 1));
        x = ops::matmul(&scaled, &x)?;
        let cx = ops::binary(ElemMul, &x, &Array::scalar(c), w)?;
        e = ops::binary(Add, &e, &cx, w)?;
        d = if positive { ops::binary(Add, &d, &cx, w)? } else { ops::binary(Sub, &d, &cx, w)? };
        positive = !positive;
    }
    let mut result = linalg::solve(&d, &e).0;
    for _ in 0..s {
        result = ops::matmul(&result, &result)?;
    }
    one(result)
}
