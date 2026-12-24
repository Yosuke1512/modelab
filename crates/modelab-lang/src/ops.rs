// 演算子の計算。要素ごとの演算は暗黙の拡張（[1 2 3] + [10; 20] が 2×3 になる）を行う。
// どちらかが複素数なら複素数で計算し、結果の虚部がすべて 0 なら実数に戻す。
// 比較の < <= > >= は、MATLAB と同じく実部だけを比べる。

use crate::ast::{BinOp, UnOp};
use crate::error::{Result, bail};
use crate::linalg;
use crate::value::{Array, C64, Class};

pub fn unary(op: UnOp, a: &Array) -> Result<Array> {
    Ok(match op {
        UnOp::Neg => {
            let mut r = Array::num(a.rows, a.cols, a.data.iter().map(|x| -x).collect());
            r.imag = a.imag.as_ref().map(|im| im.iter().map(|x| -x).collect());
            r
        }
        UnOp::Plus => a.clone().with_class(if a.class == Class::Logical { Class::Double } else { a.class }),
        UnOp::Not => {
            let data = (0..a.numel()).map(|i| Ok(bool_to_f64(!truth_c(a.c(i))?))).collect::<Result<_>>()?;
            Array::new(Class::Logical, a.rows, a.cols, data)
        }
    })
}

fn bool_to_f64(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// 要素を論理値として読む
pub fn truth(x: f64) -> Result<bool> {
    if x.is_nan() {
        bail!("NaN は論理値に変換できません。", "NaN cannot be converted to a logical value.");
    }
    Ok(x != 0.0)
}

/// 複素数の要素を論理値として読む（0 でなければ真）
pub fn truth_c(z: C64) -> Result<bool> {
    if z.re.is_nan() || z.im.is_nan() {
        bail!("NaN は論理値に変換できません。", "NaN cannot be converted to a logical value.");
    }
    Ok(z.re != 0.0 || z.im != 0.0)
}

/// &&、|| の片側。スカラーでなければエラー
pub fn scalar_truth(a: &Array, op: BinOp) -> Result<bool> {
    if a.numel() != 1 {
        bail!("「{}」の両辺は、スカラーの論理値にしてください（{} の値があります）。", "Both sides of '{}' must be scalar logical values (got a {} value).", op.symbol(), a.size_text());
    }
    truth_c(a.c(0))
}

/// warnings: 警告（特異な行列など）を入れる
pub fn binary(op: BinOp, a: &Array, b: &Array, warnings: &mut Vec<String>) -> Result<Array> {
    if a.is_complex() || b.is_complex() {
        return complex_binary(op, a, b, warnings);
    }
    let num = Class::Double;
    match op {
        BinOp::Add => elementwise(op, a, b, num, |x, y| Ok(x + y)),
        BinOp::Sub => elementwise(op, a, b, num, |x, y| Ok(x - y)),
        BinOp::ElemMul => elementwise(op, a, b, num, |x, y| Ok(x * y)),
        BinOp::ElemDiv => elementwise(op, a, b, num, |x, y| Ok(x / y)),
        BinOp::ElemLeftDiv => elementwise(op, a, b, num, |x, y| Ok(y / x)),
        // 負の数の整数でない累乗は複素数になる
        BinOp::ElemPow if needs_complex_pow(a, b) => complex_binary(op, a, b, warnings),
        BinOp::ElemPow => elementwise(op, a, b, num, |x, y| Ok(x.powf(y))),
        BinOp::Mul if a.is_scalar() || b.is_scalar() => elementwise(op, a, b, num, |x, y| Ok(x * y)),
        BinOp::Mul => matmul(a, b),
        BinOp::Div if b.is_scalar() => elementwise(op, a, b, num, |x, y| Ok(x / y)),
        BinOp::Div => Ok(left_divide(&b.transpose(), &a.transpose(), "/", warnings)?.transpose()),
        BinOp::LeftDiv if a.is_scalar() => elementwise(op, a, b, num, |x, y| Ok(y / x)),
        BinOp::LeftDiv => left_divide(a, b, "\\", warnings),
        BinOp::Pow => matrix_power(a, b, warnings),
        BinOp::Eq => compare(op, a, b, |x, y| x == y),
        BinOp::Ne => compare(op, a, b, |x, y| x != y),
        BinOp::Lt => compare(op, a, b, |x, y| x < y),
        BinOp::Le => compare(op, a, b, |x, y| x <= y),
        BinOp::Gt => compare(op, a, b, |x, y| x > y),
        BinOp::Ge => compare(op, a, b, |x, y| x >= y),
        BinOp::And => elementwise(op, a, b, Class::Logical, |x, y| Ok(bool_to_f64(truth(x)? && truth(y)?))),
        BinOp::Or => elementwise(op, a, b, Class::Logical, |x, y| Ok(bool_to_f64(truth(x)? || truth(y)?))),
        BinOp::AndAnd | BinOp::OrOr => unreachable!("&& と || は評価器で短絡して計算する"),
    }
}

fn needs_complex_pow(a: &Array, b: &Array) -> bool {
    a.data.iter().any(|&x| x < 0.0) && b.data.iter().any(|&y| y.fract() != 0.0 && y.is_finite())
}

/// 複素数の累乗。整数乗は掛け算で求め、0 の累乗などの端も MATLAB に合わせる
pub fn cpow(z: C64, w: C64) -> C64 {
    // 実数で済むときは実数で（0^-1 = Inf なども実数の規則に合わせる）
    if z.im == 0.0 && w.im == 0.0 && (z.re >= 0.0 || w.re.fract() == 0.0 || !w.re.is_finite()) {
        return C64::new(z.re.powf(w.re), 0.0);
    }
    if w.im == 0.0 && w.re.fract() == 0.0 && w.re.abs() <= 64.0 && z != C64::new(0.0, 0.0) {
        return z.powi(w.re as i32);
    }
    if z == C64::new(0.0, 0.0) {
        return if w.re > 0.0 { C64::new(0.0, 0.0) } else { C64::new(f64::INFINITY, 0.0) };
    }
    z.powc(w)
}

fn complex_binary(op: BinOp, a: &Array, b: &Array, warnings: &mut Vec<String>) -> Result<Array> {
    match op {
        BinOp::Add => elementwise_c(op, a, b, |x, y| x + y),
        BinOp::Sub => elementwise_c(op, a, b, |x, y| x - y),
        BinOp::ElemMul => elementwise_c(op, a, b, |x, y| x * y),
        BinOp::ElemDiv => elementwise_c(op, a, b, |x, y| x / y),
        BinOp::ElemLeftDiv => elementwise_c(op, a, b, |x, y| y / x),
        BinOp::ElemPow => elementwise_c(op, a, b, cpow),
        BinOp::Mul if a.is_scalar() || b.is_scalar() => elementwise_c(op, a, b, |x, y| x * y),
        BinOp::Mul => matmul(a, b),
        BinOp::Div if b.is_scalar() => elementwise_c(op, a, b, |x, y| x / y),
        BinOp::Div => Ok(left_divide(&b.transpose(), &a.transpose(), "/", warnings)?.transpose()),
        BinOp::LeftDiv if a.is_scalar() => elementwise_c(op, a, b, |x, y| y / x),
        BinOp::LeftDiv => left_divide(a, b, "\\", warnings),
        BinOp::Pow => matrix_power(a, b, warnings),
        BinOp::Eq => compare_c(op, a, b, |x, y| x == y),
        BinOp::Ne => compare_c(op, a, b, |x, y| x != y),
        BinOp::Lt => compare(op, &a.real_part(), &b.real_part(), |x, y| x < y),
        BinOp::Le => compare(op, &a.real_part(), &b.real_part(), |x, y| x <= y),
        BinOp::Gt => compare(op, &a.real_part(), &b.real_part(), |x, y| x > y),
        BinOp::Ge => compare(op, &a.real_part(), &b.real_part(), |x, y| x >= y),
        BinOp::And | BinOp::Or => {
            let both = op == BinOp::And;
            let (Some(rows), Some(cols)) = (expand(a.rows, b.rows), expand(a.cols, b.cols)) else {
                return Err(size_error(op, a, b));
            };
            let mut data = Vec::with_capacity(rows * cols);
            for c in 0..cols {
                for r in 0..rows {
                    let (x, y) = (truth_c(pick_c(a, r, c))?, truth_c(pick_c(b, r, c))?);
                    data.push(bool_to_f64(if both { x && y } else { x || y }));
                }
            }
            Ok(Array::new(Class::Logical, rows, cols, data))
        }
        BinOp::AndAnd | BinOp::OrOr => unreachable!("&& と || は評価器で短絡して計算する"),
    }
}

fn compare(op: BinOp, a: &Array, b: &Array, f: impl Fn(f64, f64) -> bool) -> Result<Array> {
    elementwise(op, a, b, Class::Logical, |x, y| Ok(bool_to_f64(f(x, y))))
}

fn compare_c(op: BinOp, a: &Array, b: &Array, f: impl Fn(C64, C64) -> bool) -> Result<Array> {
    let r = elementwise_c(op, a, b, |x, y| C64::new(bool_to_f64(f(x, y)), 0.0))?;
    Ok(r.with_class(Class::Logical))
}

fn expand(m: usize, n: usize) -> Option<usize> {
    if m == n {
        Some(m)
    } else if m == 1 {
        Some(n)
    } else if n == 1 {
        Some(m)
    } else {
        None
    }
}

fn size_error(op: BinOp, a: &Array, b: &Array) -> crate::error::Error {
    crate::error::Error::new(crate::tr!("行列の大きさが合いません: {} と {} の「{}」。", "Matrix sizes do not match: {} and {} for '{}'.", a.size_text(), b.size_text(), op.symbol()))
}

fn pick(a: &Array, r: usize, c: usize) -> f64 {
    a.get(if a.rows == 1 { 0 } else { r }, if a.cols == 1 { 0 } else { c })
}

fn pick_c(a: &Array, r: usize, c: usize) -> C64 {
    a.get_c(if a.rows == 1 { 0 } else { r }, if a.cols == 1 { 0 } else { c })
}

/// 要素ごとの演算（暗黙の拡張つき）
pub fn elementwise(
    op: BinOp,
    a: &Array,
    b: &Array,
    class: Class,
    mut f: impl FnMut(f64, f64) -> Result<f64>,
) -> Result<Array> {
    let (Some(rows), Some(cols)) = (expand(a.rows, b.rows), expand(a.cols, b.cols)) else {
        return Err(size_error(op, a, b));
    };
    let mut data = Vec::with_capacity(rows * cols);
    for c in 0..cols {
        for r in 0..rows {
            data.push(f(pick(a, r, c), pick(b, r, c))?);
        }
    }
    Ok(Array::new(class, rows, cols, data))
}

/// 複素数の要素ごとの演算（暗黙の拡張つき）
pub fn elementwise_c(op: BinOp, a: &Array, b: &Array, f: impl Fn(C64, C64) -> C64) -> Result<Array> {
    let (Some(rows), Some(cols)) = (expand(a.rows, b.rows), expand(a.cols, b.cols)) else {
        return Err(size_error(op, a, b));
    };
    let mut values = Vec::with_capacity(rows * cols);
    for c in 0..cols {
        for r in 0..rows {
            values.push(f(pick_c(a, r, c), pick_c(b, r, c)));
        }
    }
    Ok(Array::from_complex(rows, cols, values))
}

pub fn matmul(a: &Array, b: &Array) -> Result<Array> {
    if a.cols != b.rows {
        bail!(
            "行列の積の大きさが合いません: {} と {}。左の列の数と右の行の数をそろえてください。要素ごとの積なら「.*」を使います。",
            "Matrix sizes do not match for the product: {} and {}. The number of columns on the left must equal the number of rows on the right. For an elementwise product, use '.*'.",
            a.size_text(),
            b.size_text()
        );
    }
    if a.is_complex() || b.is_complex() || a.rows * a.cols * b.cols > 64 * 64 * 64 {
        // 複素数と大きな行列は faer に任せる
        return Ok(linalg::matmul(a, b));
    }
    let (n, m, p) = (a.rows, a.cols, b.cols);
    let mut data = vec![0.0; n * p];
    for j in 0..p {
        for k in 0..m {
            let bkj = b.data[j * m + k];
            let column = &a.data[k * n..(k + 1) * n];
            for (out, aik) in data[j * n..(j + 1) * n].iter_mut().zip(column) {
                *out += aik * bkj;
            }
        }
    }
    Ok(Array::num(n, p, data))
}

/// 部分ピボット選択つきの LU 分解（実数の正方行列）。lu には L（対角は 1、省略）と U をまとめて入れる
pub struct Lu {
    n: usize,
    lu: Vec<f64>,
    perm: Vec<usize>,
    sign: f64,
    pub singular: bool,
}

pub fn lu(a: &Array) -> Lu {
    let n = a.rows;
    let mut m = a.data.clone();
    let mut perm: Vec<usize> = (0..n).collect();
    let mut sign = 1.0;
    let mut singular = false;
    for k in 0..n {
        let (p, max) = (k..n).map(|i| (i, m[k * n + i].abs())).fold((k, -1.0), |best, cur| if cur.1 > best.1 { cur } else { best });
        if max == 0.0 || max.is_nan() {
            singular = true;
            continue;
        }
        if p != k {
            for j in 0..n {
                m.swap(j * n + p, j * n + k);
            }
            perm.swap(p, k);
            sign = -sign;
        }
        let pivot = m[k * n + k];
        for i in k + 1..n {
            let factor = m[k * n + i] / pivot;
            m[k * n + i] = factor;
            for j in k + 1..n {
                m[j * n + i] -= factor * m[j * n + k];
            }
        }
    }
    Lu { n, lu: m, perm, sign, singular }
}

impl Lu {
    pub fn det(&self) -> f64 {
        (0..self.n).fold(self.sign, |d, k| d * self.lu[k * self.n + k])
    }

    pub fn solve(&self, b: &Array) -> Array {
        let n = self.n;
        let mut data = Vec::with_capacity(n * b.cols);
        for c in 0..b.cols {
            let mut x: Vec<f64> = self.perm.iter().map(|&p| b.get(p, c)).collect();
            for i in 0..n {
                for k in 0..i {
                    x[i] -= self.lu[k * n + i] * x[k];
                }
            }
            for i in (0..n).rev() {
                for k in i + 1..n {
                    x[i] -= self.lu[k * n + i] * x[k];
                }
                x[i] /= self.lu[i * n + i];
            }
            data.extend(x);
        }
        Array::num(n, b.cols, data)
    }
}

pub fn singular_warning() -> String {
    crate::lang::pick("行列が特異なため、結果は正しくない可能性があります。", "Matrix is singular. The result may be inaccurate.").to_string()
}

fn left_divide(a: &Array, b: &Array, symbol: &str, warnings: &mut Vec<String>) -> Result<Array> {
    if a.rows != b.rows {
        bail!("「{symbol}」の大きさが合いません: {} と {}。", "Sizes do not match for '{symbol}': {} and {}.", a.size_text(), b.size_text());
    }
    if !a.is_square() {
        // 正方でなければ最小二乗解（MATLAB と同じ）
        return Ok(linalg::least_squares(a, b));
    }
    if a.is_complex() || b.is_complex() {
        let (x, singular) = linalg::solve(a, b);
        if singular {
            warnings.push(singular_warning());
        }
        return Ok(x);
    }
    let lu = lu(a);
    if lu.singular {
        warnings.push(singular_warning());
    }
    Ok(lu.solve(b))
}

pub fn inverse(a: &Array, warnings: &mut Vec<String>) -> Result<Array> {
    if !a.is_square() {
        bail!("逆行列は正方行列にだけ求められます（{}）。", "The inverse is defined only for square matrices ({}).", a.size_text());
    }
    if a.is_complex() {
        let (inv, singular) = linalg::inverse(a);
        if singular {
            warnings.push(singular_warning());
            return Ok(Array::num(a.rows, a.cols, vec![f64::INFINITY; a.numel()]));
        }
        return Ok(inv);
    }
    let lu = lu(a);
    if lu.singular {
        warnings.push(singular_warning());
        return Ok(Array::num(a.rows, a.cols, vec![f64::INFINITY; a.numel()]));
    }
    Ok(lu.solve(&identity(a.rows)))
}

pub fn identity(n: usize) -> Array {
    let mut m = Array::zeros(n, n);
    for i in 0..n {
        m.data[i * n + i] = 1.0;
    }
    m
}

fn matrix_power(a: &Array, b: &Array, warnings: &mut Vec<String>) -> Result<Array> {
    if a.is_scalar() && b.is_scalar() {
        return Ok(Array::complex_scalar(cpow(a.c(0), b.c(0))));
    }
    let usage = crate::lang::pick("行列の累乗は、正方行列の整数乗だけ使えます。要素ごとの累乗なら「.^」を使います", "A matrix power needs a square matrix and an integer exponent. For an elementwise power, use '.^'");
    if !b.is_scalar() || !a.is_square() || b.is_complex() {
        bail!("{usage}（{} と {}）。", "{usage} ({} and {}).", a.size_text(), b.size_text());
    }
    let e = b.data[0];
    if e.fract() != 0.0 || !e.is_finite() {
        bail!("{usage}（指数 {}）。", "{usage} (exponent {}).", crate::display::fmt_g(e, 5));
    }
    let mut base = if e < 0.0 { inverse(a, warnings)? } else { a.clone().with_class(Class::Double) };
    let mut k = e.abs() as u64;
    let mut result = identity(a.rows);
    while k > 0 {
        if k & 1 == 1 {
            result = matmul(&result, &base)?;
        }
        k >>= 1;
        if k > 0 {
            base = matmul(&base, &base)?;
        }
    }
    Ok(result)
}

/// start:step:stop の要素の数と値。for k = 1:n で、行列を作らずに数えるのにも使う
pub struct RangeSpec {
    start: f64,
    step: f64,
    stop: f64,
    tol: f64,
    pub len: usize,
}

impl RangeSpec {
    pub fn new(start: f64, step: f64, stop: f64) -> Self {
        let empty = Self { start, step, stop, tol: 0.0, len: 0 };
        if !(start.is_finite() && step.is_finite() && stop.is_finite()) || step == 0.0 {
            return empty;
        }
        if (step > 0.0 && start > stop) || (step < 0.0 && start < stop) {
            return empty;
        }
        let q = (stop - start) / step;
        let tol = 4.0 * f64::EPSILON * q.abs().max(1.0);
        let len = (q + tol).floor() as usize + 1;
        Self { start, step, stop, tol, len }
    }

    pub fn value(&self, k: usize) -> f64 {
        let x = self.start + k as f64 * self.step;
        // 0:0.1:1 の終わりがちょうど 1 になるように
        if k + 1 == self.len && (x - self.stop).abs() <= self.tol * self.step.abs() { self.stop } else { x }
    }
}

pub fn range(start: f64, step: f64, stop: f64) -> Array {
    let spec = RangeSpec::new(start, step, stop);
    Array::row((0..spec.len).map(|k| spec.value(k)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_ends_exactly() {
        let r = range(0.0, 0.1, 1.0);
        assert_eq!(r.numel(), 11);
        assert_eq!(r.data[10], 1.0);
        assert_eq!(range(1.0, 1.0, 0.0).cols, 0);
    }

    #[test]
    fn lu_solves() {
        let a = Array::num(2, 2, vec![4.0, 2.0, 3.0, 1.0]);
        let b = Array::num(2, 1, vec![10.0, 4.0]);
        let x = lu(&a).solve(&b);
        assert!((x.data[0] - 1.0).abs() < 1e-12 && (x.data[1] - 2.0).abs() < 1e-12);
        assert!((lu(&a).det() - -2.0).abs() < 1e-12);
    }

    #[test]
    fn complex_arithmetic() {
        let z = Array::complex_scalar(C64::new(1.0, 2.0));
        let w = Array::complex_scalar(C64::new(3.0, -1.0));
        let p = binary(BinOp::Mul, &z, &w, &mut Vec::new()).unwrap();
        assert_eq!(p.c(0), C64::new(5.0, 5.0));
        // (1+2i) - (1+2i) は実数に戻る
        let d = binary(BinOp::Sub, &z, &z, &mut Vec::new()).unwrap();
        assert!(!d.is_complex());
        // (-8)^(1/3) は複素数
        let r = binary(BinOp::ElemPow, &Array::scalar(-8.0), &Array::scalar(1.0 / 3.0), &mut Vec::new()).unwrap();
        assert!((r.c(0) - C64::new(1.0, 3f64.sqrt())).norm() < 1e-12);
    }
}
