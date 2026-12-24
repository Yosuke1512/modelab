// faer との橋渡し。行列（Array）を faer の行列に変え、分解の結果を Array に戻す。
// 実数の行列は f64、複素数の行列は c64 のまま計算する。

use faer::linalg::solvers::{DenseSolveCore, Solve, SolveLstsq};
use faer::{Mat, MatRef, Side, c64};

use crate::error::{Result, bail};
use crate::ops;
use crate::value::{Array, C64};

pub fn real_mat(a: &Array) -> Mat<f64> {
    Mat::from_fn(a.rows, a.cols, |i, j| a.get(i, j))
}

pub fn complex_mat(a: &Array) -> Mat<c64> {
    Mat::from_fn(a.rows, a.cols, |i, j| a.get_c(i, j))
}

pub fn from_real(m: MatRef<'_, f64>) -> Array {
    let (rows, cols) = (m.nrows(), m.ncols());
    let mut data = Vec::with_capacity(rows * cols);
    for j in 0..cols {
        for i in 0..rows {
            data.push(m[(i, j)]);
        }
    }
    Array::num(rows, cols, data)
}

pub fn from_complex(m: MatRef<'_, c64>) -> Array {
    let (rows, cols) = (m.nrows(), m.ncols());
    let mut values = Vec::with_capacity(rows * cols);
    for j in 0..cols {
        for i in 0..rows {
            values.push(m[(i, j)]);
        }
    }
    Array::from_complex(rows, cols, values)
}

// 上三角の対角に 0 があれば特異
fn singular_real(u: MatRef<'_, f64>) -> bool {
    (0..u.nrows().min(u.ncols())).any(|k| u[(k, k)] == 0.0)
}

fn singular_complex(u: MatRef<'_, c64>) -> bool {
    (0..u.nrows().min(u.ncols())).any(|k| u[(k, k)] == c64::new(0.0, 0.0))
}

/// 正方行列の A x = B を解く。戻り値の bool は特異か
pub fn solve(a: &Array, b: &Array) -> (Array, bool) {
    if a.is_complex() || b.is_complex() {
        let lu = complex_mat(a).partial_piv_lu();
        let x = lu.solve(complex_mat(b));
        return (from_complex(x.as_ref()), singular_complex(lu.U()));
    }
    let lu = real_mat(a).partial_piv_lu();
    let x = lu.solve(real_mat(b));
    (from_real(x.as_ref()), singular_real(lu.U()))
}

/// 正方でない A x = B を、最小二乗の意味で解く（QR 分解）
pub fn least_squares(a: &Array, b: &Array) -> Array {
    if a.is_complex() || b.is_complex() {
        let qr = complex_mat(a).col_piv_qr();
        return from_complex(qr.solve_lstsq(complex_mat(b)).as_ref());
    }
    let qr = real_mat(a).col_piv_qr();
    from_real(qr.solve_lstsq(real_mat(b)).as_ref())
}

/// 正方行列の逆行列。戻り値の bool は特異か
pub fn inverse(a: &Array) -> (Array, bool) {
    if a.is_complex() {
        let lu = complex_mat(a).partial_piv_lu();
        return (from_complex(lu.inverse().as_ref()), singular_complex(lu.U()));
    }
    let lu = real_mat(a).partial_piv_lu();
    (from_real(lu.inverse().as_ref()), singular_real(lu.U()))
}

pub fn determinant(a: &Array) -> C64 {
    if a.is_complex() { complex_mat(a).determinant() } else { C64::new(real_mat(a).determinant(), 0.0) }
}

/// 固有値と、求めれば固有ベクトル。エルミート（実対称）なら固有値は実数で、小さい順に並べる
pub fn eig(a: &Array, vectors: bool) -> Result<(Vec<C64>, Option<Array>)> {
    if !a.is_square() {
        bail!("固有値は正方行列にだけ求められます（{}）。", "Eigenvalues are defined only for square matrices ({}).", a.size_text());
    }
    if a.data.iter().chain(a.imag.iter().flatten()).any(|x| !x.is_finite()) {
        bail!("Inf や NaN を含む行列の固有値は求められません。", "Cannot compute eigenvalues of a matrix with Inf or NaN.");
    }
    let failed = |_| crate::error::Error::new(crate::lang::pick("固有値の計算が収束しませんでした。", "The eigenvalue computation did not converge."));
    if is_hermitian(a) {
        if a.is_complex() {
            let evd = complex_mat(a).self_adjoint_eigen(Side::Lower).map_err(failed)?;
            let values = (0..a.rows).map(|k| C64::new(evd.S().column_vector()[k].re, 0.0)).collect();
            return Ok((values, vectors.then(|| from_complex(evd.U()))));
        }
        let evd = real_mat(a).self_adjoint_eigen(Side::Lower).map_err(failed)?;
        let values = (0..a.rows).map(|k| C64::new(evd.S().column_vector()[k], 0.0)).collect();
        return Ok((values, vectors.then(|| from_real(evd.U()))));
    }
    let evd = if a.is_complex() { complex_mat(a).eigen() } else { real_mat(a).eigen() }.map_err(failed)?;
    let values = (0..a.rows).map(|k| evd.S().column_vector()[k]).collect();
    Ok((values, vectors.then(|| from_complex(evd.U()))))
}

fn is_hermitian(a: &Array) -> bool {
    (0..a.rows).all(|i| (0..=i).all(|j| a.get_c(i, j) == a.get_c(j, i).conj()))
}

/// 特異値（大きい順）
pub fn singular_values(a: &Array) -> Result<Vec<f64>> {
    let failed = |_| crate::error::Error::new(crate::lang::pick("特異値分解が収束しませんでした。", "The singular value decomposition did not converge."));
    if a.is_complex() {
        return complex_mat(a).singular_values().map_err(failed);
    }
    real_mat(a).singular_values().map_err(failed)
}

/// 特異値分解 A = U S V'（thin なら経済サイズ）
pub fn svd(a: &Array, thin: bool) -> Result<(Array, Array, Array)> {
    let failed = |_| crate::error::Error::new(crate::lang::pick("特異値分解が収束しませんでした。", "The singular value decomposition did not converge."));
    let k = a.rows.min(a.cols);
    let (u, s, v) = if a.is_complex() {
        let m = complex_mat(a);
        let svd = if thin { m.thin_svd() } else { m.svd() }.map_err(failed)?;
        let s: Vec<f64> = (0..k).map(|i| svd.S().column_vector()[i].re).collect();
        (from_complex(svd.U()), s, from_complex(svd.V()))
    } else {
        let m = real_mat(a);
        let svd = if thin { m.thin_svd() } else { m.svd() }.map_err(failed)?;
        let s: Vec<f64> = (0..k).map(|i| svd.S().column_vector()[i]).collect();
        (from_real(svd.U()), s, from_real(svd.V()))
    };
    let (sr, sc) = if thin { (k, k) } else { (a.rows, a.cols) };
    let mut sm = Array::zeros(sr, sc);
    for (i, x) in s.into_iter().enumerate() {
        sm.data[i * sr + i] = x;
    }
    Ok((u, sm, v))
}

/// QR 分解 A = Q R（thin なら経済サイズ。そうでなければ Q は m×m、R は m×n）
pub fn qr(a: &Array, thin: bool) -> (Array, Array) {
    let (q, r) = if a.is_complex() {
        let qr = complex_mat(a).qr();
        if thin {
            (from_complex(qr.compute_thin_Q().as_ref()), from_complex(qr.thin_R()))
        } else {
            (from_complex(qr.compute_Q().as_ref()), from_complex(qr.R()))
        }
    } else {
        let qr = real_mat(a).qr();
        if thin {
            (from_real(qr.compute_thin_Q().as_ref()), from_real(qr.thin_R()))
        } else {
            (from_real(qr.compute_Q().as_ref()), from_real(qr.R()))
        }
    };
    if thin || r.rows == a.rows {
        return (q, r);
    }
    // 全サイズの R は、足りない行を 0 で埋めて m×n にする
    let mut values = vec![C64::new(0.0, 0.0); a.rows * a.cols];
    for j in 0..r.cols {
        for i in 0..r.rows {
            values[j * a.rows + i] = r.get_c(i, j);
        }
    }
    (q, Array::from_complex(a.rows, a.cols, values))
}

/// LU 分解 P A = L U。戻り値は (L, U, P)
pub fn lu(a: &Array) -> (Array, Array, Array) {
    let n = a.rows;
    let permutation = |fwd: &[usize]| {
        let mut p = Array::zeros(n, n);
        for (i, &j) in fwd.iter().enumerate() {
            p.data[j * n + i] = 1.0;
        }
        p
    };
    if a.is_complex() {
        let lu = complex_mat(a).partial_piv_lu();
        let p = permutation(lu.P().arrays().0);
        return (from_complex(lu.L()), from_complex(lu.U()), p);
    }
    let lu = real_mat(a).partial_piv_lu();
    let p = permutation(lu.P().arrays().0);
    (from_real(lu.L()), from_real(lu.U()), p)
}

/// コレスキー分解 A = R' R（R は上三角）。正定値でなければ None
pub fn chol(a: &Array) -> Option<Array> {
    if a.is_complex() {
        let llt = complex_mat(a).llt(Side::Lower).ok()?;
        return Some(from_complex(llt.L()).ctranspose());
    }
    let llt = real_mat(a).llt(Side::Lower).ok()?;
    Some(from_real(llt.L()).transpose())
}

/// 正方行列の積（複素数も）
/// 行列の指数関数（正方行列、有限の値）。スケーリングと 2 乗と、6 次のパデ近似（Moler & Van Loan）
pub fn expm(a: &Array) -> Result<Array> {
    let n = a.rows;
    if n == 0 {
        return Ok(Array::empty());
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
    let mut result = solve(&d, &e).0;
    for _ in 0..s {
        result = ops::matmul(&result, &result)?;
    }
    Ok(result)
}

pub fn matmul(a: &Array, b: &Array) -> Array {
    if a.is_complex() || b.is_complex() {
        return from_complex((complex_mat(a) * complex_mat(b)).as_ref());
    }
    from_real((real_mat(a) * real_mat(b)).as_ref())
}
