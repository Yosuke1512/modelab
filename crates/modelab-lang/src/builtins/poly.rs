// 多項式の組み込み関数。多項式は係数を降べきに並べた行ベクトルで表す（[1 2 3] は x² + 2x + 3）。

use super::{Builtin, array, arity, count, one};
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::linalg;
use crate::polynomial::{
    add_c as add, conjugate_pairs, derivative_c as derivative, eval_c, from_roots, multiply_c as multiply, roots as polynomial_roots,
    trim_c as trim,
};
use crate::value::{Array, C64, Value};
use crate::lang::pick;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("roots", roots),
    ("poly", poly),
    ("polyval", polyval),
    ("conv", conv),
    ("deconv", deconv),
    ("polyfit", polyfit),
    ("polyder", polyder),
    ("polyint", polyint),
];

fn vector<'a>(name: &str, a: &'a Array) -> Result<&'a Array> {
    if !a.is_vector() && !a.is_empty() {
        bail!("「{name}」の多項式はベクトルにしてください（{}）。", "The polynomial in '{name}' must be a vector ({}).", a.size_text());
    }
    Ok(a)
}

fn coefficients(name: &str, a: &Array) -> Result<Vec<C64>> {
    Ok(vector(name, a)?.complex_values())
}

fn row(values: Vec<C64>) -> Array {
    let n = values.len();
    Array::from_complex(1, n, values)
}

fn column(values: Vec<C64>) -> Array {
    let n = values.len();
    Array::from_complex(n, 1, values)
}

// 根（先頭の 0 は除き、末尾の 0 は根 0 にする。残りはコンパニオン行列の固有値）
fn roots(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("roots", &args, 1, 1)?;
    let p = coefficients("roots", array(&args, 0)?)?;
    one(column(polynomial_roots(&p)?))
}

// poly(r): 根 r の多項式。poly(A): 正方行列 A の特性多項式
fn poly(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("poly", &args, 1, 1)?;
    let a = array(&args, 0)?;
    let real_input = !a.is_complex();
    let (r, real_result) = if a.is_vector() || a.is_empty() {
        let r = a.complex_values();
        let real = conjugate_pairs(&r);
        (r, real)
    } else if a.is_square() {
        (linalg::eig(a, false)?.0, real_input)
    } else {
        bail!("poly には根のベクトルか、正方行列を渡してください（{}）。", "poly needs a vector of roots or a square matrix ({}).", a.size_text());
    };
    let mut c = from_roots(&r);
    if real_result {
        c.iter_mut().for_each(|z| z.im = 0.0);
    }
    one(row(c))
}

// 多項式の値（ホーナー法）。x と同じ形で返す
fn polyval(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("polyval", &args, 2, 2)?;
    let p = coefficients("polyval", array(&args, 0)?)?;
    let x = array(&args, 1)?;
    let values = x.complex_values().into_iter().map(|z| eval_c(&p, z));
    one(Array::from_complex(x.rows, x.cols, values))
}

// たたみこみ（多項式の積）。両方が列ベクトルなら列ベクトル、ほかは行ベクトル
fn conv(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("conv", &args, 2, 2)?;
    let (a, b) = (array(&args, 0)?, array(&args, 1)?);
    let product = multiply(&coefficients("conv", a)?, &coefficients("conv", b)?);
    let columns = a.cols == 1 && a.rows > 1 && b.cols == 1 && b.rows > 1;
    one(if columns { column(product) } else { row(product) })
}

// [q, r] = deconv(b, a): b = conv(a, q) + r
fn deconv(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("deconv", &args, 2, 2)?;
    let b = coefficients("deconv", array(&args, 0)?)?;
    let a = coefficients("deconv", array(&args, 1)?)?;
    let Some(&lead) = a.first().filter(|z| **z != C64::new(0.0, 0.0)) else {
        bail!("deconv の割る多項式の先頭の係数は 0 にできません。", "The leading coefficient of the divisor in deconv cannot be 0.");
    };
    if b.len() < a.len() {
        let mut out = vec![Array::scalar(0.0).into()];
        if nargout >= 2 {
            out.push(row(b).into());
        }
        return Ok(out);
    }
    let mut remainder = b.clone();
    let mut q = vec![C64::new(0.0, 0.0); b.len() - a.len() + 1];
    for k in 0..q.len() {
        let factor = remainder[k] / lead;
        q[k] = factor;
        for (j, &c) in a.iter().enumerate() {
            remainder[k + j] -= factor * c;
        }
    }
    // 割り切れた部分はちょうど 0 にする
    for z in remainder.iter_mut().take(q.len()) {
        *z = C64::new(0.0, 0.0);
    }
    let mut out = vec![row(q).into()];
    if nargout >= 2 {
        out.push(row(remainder).into());
    }
    Ok(out)
}

// 最小二乗の多項式の当てはめ。n 次の係数を行ベクトルで返す
fn polyfit(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("polyfit", &args, 3, 3)?;
    let x = vector("polyfit", array(&args, 0)?)?;
    let y = vector("polyfit", array(&args, 1)?)?;
    let n = count(array(&args, 2)?, pick("polyfit の次数", "the degree in polyfit"))?;
    if x.numel() != y.numel() {
        bail!("polyfit の x と y の要素の数が合いません（{} と {}）。", "The numbers of elements of x and y in polyfit differ ({} and {}).", x.numel(), y.numel());
    }
    let m = x.numel();
    // ヴァンデルモンド行列（列優先）
    let mut v = Vec::with_capacity(m * (n + 1));
    for j in 0..=n {
        let power = (n - j) as i32;
        v.extend(x.data.iter().map(|&t| t.powi(power)));
    }
    let vandermonde = Array::num(m, n + 1, v);
    let rhs = Array::num(m, 1, y.data.clone());
    let p = linalg::least_squares(&vandermonde, &rhs);
    one(Array::row(p.data))
}

// polyder(p)、polyder(a, b)（積の導関数）、[q, d] = polyder(b, a)（商 b/a の導関数 q/d）
fn polyder(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("polyder", &args, 1, 2)?;
    let p = coefficients("polyder", array(&args, 0)?)?;
    let Some(second) = args.get(1) else { return one(row(trim(&derivative(&p)))) };
    let a = coefficients("polyder", second.array()?)?;
    if nargout < 2 {
        // (p·a)' = p'·a + p·a'
        let result = add(&multiply(&derivative(&p), &a), &multiply(&p, &derivative(&a)), 1.0);
        return one(row(trim(&result)));
    }
    // (b/a)' = (b'·a − b·a') / a²
    let numerator = add(&multiply(&derivative(&p), &a), &multiply(&p, &derivative(&a)), -1.0);
    Ok(vec![row(trim(&numerator)).into(), row(trim(&multiply(&a, &a))).into()])
}

// 不定積分。定数項は k（既定 0）
fn polyint(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("polyint", &args, 1, 2)?;
    let p = coefficients("polyint", array(&args, 0)?)?;
    let k = match args.get(1) {
        Some(k) => k.array()?.c(0),
        None => C64::new(0.0, 0.0),
    };
    let n = p.len();
    let mut out: Vec<C64> = p.iter().enumerate().map(|(i, &c)| c / (n - i) as f64).collect();
    out.push(k);
    one(row(out))
}
