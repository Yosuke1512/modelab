// 多項式の計算。係数は降べきに並べる（[1, 2, 3] は x² + 2x + 3）。
// 組み込み関数（roots、conv など）と伝達関数の計算で使う。

use crate::error::{Result, bail};
use crate::linalg;
use crate::value::{Array, C64};

const ZERO: C64 = C64::new(0.0, 0.0);

/// 先頭の 0 を除く（すべて 0 なら [0]）
pub fn trim(p: &[f64]) -> Vec<f64> {
    match p.iter().position(|&c| c != 0.0) {
        Some(k) => p[k..].to_vec(),
        None => vec![0.0],
    }
}

pub fn trim_c(p: &[C64]) -> Vec<C64> {
    match p.iter().position(|&c| c != ZERO) {
        Some(k) => p[k..].to_vec(),
        None => vec![ZERO],
    }
}

pub fn is_zero(p: &[f64]) -> bool {
    p.iter().all(|&c| c == 0.0)
}

/// 次数（すべて 0 なら 0）
pub fn degree(p: &[f64]) -> usize {
    trim(p).len() - 1
}

pub fn multiply(a: &[f64], b: &[f64]) -> Vec<f64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

pub fn multiply_c(a: &[C64], b: &[C64]) -> Vec<C64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![ZERO; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

/// a + sign·b（右をそろえて足す）
pub fn add(a: &[f64], b: &[f64], sign: f64) -> Vec<f64> {
    let n = a.len().max(b.len());
    let mut out = vec![0.0; n];
    for (i, &x) in a.iter().enumerate() {
        out[n - a.len() + i] += x;
    }
    for (i, &y) in b.iter().enumerate() {
        out[n - b.len() + i] += sign * y;
    }
    out
}

pub fn add_c(a: &[C64], b: &[C64], sign: f64) -> Vec<C64> {
    let n = a.len().max(b.len());
    let mut out = vec![ZERO; n];
    for (i, &x) in a.iter().enumerate() {
        out[n - a.len() + i] += x;
    }
    for (i, &y) in b.iter().enumerate() {
        out[n - b.len() + i] += y * sign;
    }
    out
}

pub fn scale(p: &[f64], k: f64) -> Vec<f64> {
    p.iter().map(|c| c * k).collect()
}

pub fn derivative_c(p: &[C64]) -> Vec<C64> {
    let n = p.len();
    if n <= 1 {
        return vec![ZERO];
    }
    p[..n - 1].iter().enumerate().map(|(i, &c)| c * (n - 1 - i) as f64).collect()
}

/// p(z)（ホーナー法）
pub fn eval(p: &[f64], z: C64) -> C64 {
    p.iter().fold(ZERO, |acc, &c| acc * z + c)
}

pub fn eval_c(p: &[C64], z: C64) -> C64 {
    p.iter().fold(ZERO, |acc, &c| acc * z + c)
}

/// 根。先頭の 0 は除き、末尾の 0 は根 0 にする。残りはコンパニオン行列の固有値（MATLAB と同じ）
pub fn roots(p: &[C64]) -> Result<Vec<C64>> {
    if p.iter().any(|z| !z.re.is_finite() || !z.im.is_finite()) {
        bail!("多項式の係数に Inf や NaN があるので、根を求められません。", "Cannot find the roots of a polynomial with Inf or NaN coefficients.");
    }
    let nonzero: Vec<usize> = (0..p.len()).filter(|&i| p[i] != ZERO).collect();
    let (Some(&first), Some(&last)) = (nonzero.first(), nonzero.last()) else {
        return Ok(Vec::new());
    };
    let zeros_at_end = p.len() - 1 - last;
    let p = &p[first..=last];
    let n = p.len() - 1;
    let mut result = Vec::with_capacity(n + zeros_at_end);
    if n >= 1 {
        let mut companion = vec![ZERO; n * n];
        for j in 0..n {
            companion[j * n] = -p[j + 1] / p[0];
        }
        for i in 1..n {
            companion[(i - 1) * n + i] = C64::new(1.0, 0.0);
        }
        let (values, _) = linalg::eig(&Array::from_complex(n, n, companion), false)?;
        result.extend(values);
    }
    result.extend(std::iter::repeat_n(ZERO, zeros_at_end));
    Ok(result)
}

pub fn roots_real(p: &[f64]) -> Result<Vec<C64>> {
    roots(&p.iter().map(|&c| C64::new(c, 0.0)).collect::<Vec<_>>())
}

/// 根 r を持つ、先頭が 1 の多項式。根が共役の組になっていれば係数は実数
pub fn from_roots(r: &[C64]) -> Vec<C64> {
    let mut c = vec![C64::new(1.0, 0.0)];
    for &z in r {
        c = multiply_c(&c, &[C64::new(1.0, 0.0), -z]);
    }
    c
}

/// 根が共役の組になっているか（実数の多項式の根か）
pub fn conjugate_pairs(r: &[C64]) -> bool {
    let mut remaining: Vec<C64> = r.to_vec();
    while let Some(z) = remaining.pop() {
        if z.im == 0.0 {
            continue;
        }
        let tolerance = 1e-9 * z.norm().max(1.0);
        match remaining.iter().position(|w| (*w - z.conj()).norm() <= tolerance) {
            Some(k) => {
                remaining.swap_remove(k);
            }
            None => return false,
        }
    }
    true
}

/// 実数の係数の多項式を、根から作る（虚部は捨てる）
pub fn real_from_roots(r: &[C64]) -> Vec<f64> {
    from_roots(r).into_iter().map(|c| c.re).collect()
}

/// 多項式の割り算 b = a·q + r（q と r を返す。r は b と同じ長さ）
pub fn divide(b: &[f64], a: &[f64]) -> Result<(Vec<f64>, Vec<f64>)> {
    let a = trim(a);
    if is_zero(&a) {
        bail!("多項式を 0 で割ることはできません。", "Cannot divide a polynomial by 0.");
    }
    if b.len() < a.len() {
        return Ok((vec![0.0], b.to_vec()));
    }
    let mut remainder = b.to_vec();
    let mut q = vec![0.0; b.len() - a.len() + 1];
    for k in 0..q.len() {
        let factor = remainder[k] / a[0];
        q[k] = factor;
        for (j, &c) in a.iter().enumerate() {
            remainder[k + j] -= factor * c;
        }
        remainder[k] = 0.0;
    }
    Ok((q, remainder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(multiply(&[1.0, 1.0], &[1.0, -1.0]), [1.0, 0.0, -1.0]);
        assert_eq!(add(&[1.0, 2.0, 3.0], &[1.0, 1.0], -1.0), [1.0, 1.0, 2.0]);
        assert_eq!(trim(&[0.0, 0.0, 2.0, 1.0]), [2.0, 1.0]);
        assert_eq!(degree(&[0.0, 0.0]), 0);
        let (q, r) = divide(&[1.0, 2.0, 3.0], &[1.0, 1.0]).unwrap();
        assert_eq!((q, r), (vec![1.0, 1.0], vec![0.0, 0.0, 2.0]));
        assert_eq!(eval(&[1.0, 2.0, 3.0], C64::new(2.0, 0.0)), C64::new(11.0, 0.0));
        let mut r = roots_real(&[1.0, -3.0, 2.0]).unwrap();
        r.sort_by(|a, b| a.re.partial_cmp(&b.re).unwrap());
        assert!((r[0].re - 1.0).abs() < 1e-12 && (r[1].re - 2.0).abs() < 1e-12);
    }
}
