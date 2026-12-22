// 多項式の組み込み関数。多項式は係数を降べきに並べた行ベクトルで表す（[1 2 3] は x² + 2x + 3）。

use super::{Builtin, array, arity, count, one};
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::linalg;
use crate::value::{Array, C64, Value};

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
        bail!("「{name}」の多項式はベクトルにしてください（{}）。", a.size_text());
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

// 根。先頭の 0 は除き、末尾の 0 は根 0 にする。残りはコンパニオン行列の固有値（MATLAB と同じ）
fn roots(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("roots", &args, 1, 1)?;
    let p = coefficients("roots", array(&args, 0)?)?;
    if p.iter().any(|z| !z.re.is_finite() || !z.im.is_finite()) {
        bail!("roots の係数に Inf や NaN は使えません。");
    }
    let nonzero: Vec<usize> = (0..p.len()).filter(|&i| p[i] != C64::new(0.0, 0.0)).collect();
    let (Some(&first), Some(&last)) = (nonzero.first(), nonzero.last()) else {
        return one(Array::num(0, 1, Vec::new()));
    };
    let zeros_at_end = p.len() - 1 - last;
    let p = &p[first..=last];
    let n = p.len() - 1;
    let mut result = Vec::with_capacity(n + zeros_at_end);
    if n >= 1 {
        let mut companion = vec![C64::new(0.0, 0.0); n * n];
        for j in 0..n {
            companion[j * n] = -p[j + 1] / p[0];
        }
        for i in 1..n {
            companion[(i - 1) * n + i] = C64::new(1.0, 0.0);
        }
        let (values, _) = linalg::eig(&Array::from_complex(n, n, companion), false)?;
        result.extend(values);
    }
    result.extend(std::iter::repeat_n(C64::new(0.0, 0.0), zeros_at_end));
    one(column(result))
}

fn multiply(a: &[C64], b: &[C64]) -> Vec<C64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![C64::new(0.0, 0.0); a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

// 根が共役の組になっていれば（実数の多項式の根なら）、係数は実数にする
fn conjugate_pairs(r: &[C64]) -> bool {
    let mut remaining: Vec<C64> = r.to_vec();
    while let Some(z) = remaining.pop() {
        if z.im == 0.0 {
            continue;
        }
        match remaining.iter().position(|w| *w == z.conj()) {
            Some(k) => {
                remaining.swap_remove(k);
            }
            None => return false,
        }
    }
    true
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
        bail!("poly には根のベクトルか、正方行列を渡してください（{}）。", a.size_text());
    };
    let mut c = vec![C64::new(1.0, 0.0)];
    for z in r {
        c = multiply(&c, &[C64::new(1.0, 0.0), -z]);
    }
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
    let values = x.complex_values().into_iter().map(|z| p.iter().fold(C64::new(0.0, 0.0), |acc, &c| acc * z + c));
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
        bail!("deconv の割る多項式の先頭の係数は 0 にできません。");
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
    let n = count(array(&args, 2)?, "polyfit の次数")?;
    if x.numel() != y.numel() {
        bail!("polyfit の x と y の要素の数が合いません（{} と {}）。", x.numel(), y.numel());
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

fn derivative(p: &[C64]) -> Vec<C64> {
    let n = p.len();
    if n <= 1 {
        return vec![C64::new(0.0, 0.0)];
    }
    p[..n - 1].iter().enumerate().map(|(i, &c)| c * (n - 1 - i) as f64).collect()
}

// 先頭の 0 を除く（すべて 0 なら [0]）
fn trim(p: Vec<C64>) -> Vec<C64> {
    match p.iter().position(|z| *z != C64::new(0.0, 0.0)) {
        Some(k) => p[k..].to_vec(),
        None => vec![C64::new(0.0, 0.0)],
    }
}

fn add(a: &[C64], b: &[C64], sign: f64) -> Vec<C64> {
    let n = a.len().max(b.len());
    let mut out = vec![C64::new(0.0, 0.0); n];
    for (i, &x) in a.iter().enumerate() {
        out[n - a.len() + i] += x;
    }
    for (i, &y) in b.iter().enumerate() {
        out[n - b.len() + i] += y * sign;
    }
    out
}

// polyder(p)、polyder(a, b)（積の導関数）、[q, d] = polyder(b, a)（商 b/a の導関数 q/d）
fn polyder(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("polyder", &args, 1, 2)?;
    let p = coefficients("polyder", array(&args, 0)?)?;
    let Some(second) = args.get(1) else { return one(row(trim(derivative(&p)))) };
    let a = coefficients("polyder", second.array()?)?;
    if nargout < 2 {
        // (p·a)' = p'·a + p·a'
        let result = add(&multiply(&derivative(&p), &a), &multiply(&p, &derivative(&a)), 1.0);
        return one(row(trim(result)));
    }
    // (b/a)' = (b'·a − b·a') / a²
    let numerator = add(&multiply(&derivative(&p), &a), &multiply(&p, &derivative(&a)), -1.0);
    Ok(vec![row(trim(numerator)).into(), row(trim(multiply(&a, &a))).into()])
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
