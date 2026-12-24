// 連続時間と離散時間の変換（c2d・d2c）。結果の分母は先頭を 1 にする（MATLAB と同じ）。
//
// - zoh（ゼロ次ホールド）: 状態空間で Φ = e^{AT}、Γ = ∫₀ᵀ e^{Aτ}dτ B を e^{[[A, B], [0, 0]]T} から求める
// - foh（一次ホールド。三角形のホールド）: e^{[[A, B, 0], [0, 0, I], [0, 0, 0]]·…} から求める（SciPy の cont2discrete と同じ形）
// - tustin（双一次変換）: s = k(z − 1)/(z + 1)、k = 2/T（prewarp なら ω/tan(ωT/2)）を多項式のまま代入する
// - matched（極と零点の写像）: z = e^{sT}。無限遠の零点は、1 つを残して z = −1 に置く。直流ゲイン（原点に極か零点があれば別の点）をそろえる
// d2c の zoh は、極を s = log(z)/T に写した分母を決めてから、c2d(zoh) が分子について線形なことを使い、分子を連立方程式で求める
// （行列の対数を使わないので、z = 1 の極（積分器）も扱える）。

use crate::control::{StateSpace, Tf, ss2tf, tf2ss};
use crate::error::{Result, bail};
use crate::linalg;
use crate::polynomial as poly;
use crate::value::{Array, C64};
use crate::lang::pick;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    Zoh,
    Foh,
    // prewarp の角周波数（なければ 2/T）
    Tustin(Option<f64>),
    Matched,
}

fn check_proper(g: &Tf) -> Result<()> {
    if g.relative_degree() < 0 {
        bail!("分子の次数が分母より高い（プロパーでない）伝達関数は、変換できません。", "Cannot convert an improper transfer function (numerator degree higher than the denominator).");
    }
    Ok(())
}

// 分母の先頭を 1 にする
fn monic(num: Vec<f64>, den: Vec<f64>, ts: Option<f64>) -> Result<Tf> {
    let den = poly::trim(&den);
    let lead = den[0];
    Tf::new(poly::scale(&num, 1.0 / lead), poly::scale(&den, 1.0 / lead), ts)
}

// 行列（列優先の Array）の部分 rows×cols を取り出す
fn block(m: &Array, r0: usize, c0: usize, rows: usize, cols: usize) -> Array {
    Array::num(rows, cols, (0..rows * cols).map(|k| m.get(r0 + k % rows, c0 + k / rows)).collect())
}

/// c2d(G, T, method)
pub fn c2d(g: &Tf, t: f64, method: Method) -> Result<Tf> {
    if g.is_discrete() {
        bail!("c2d には連続時間の伝達関数を渡してください（離散時間の系を連続時間にするのは d2c）。", "c2d needs a continuous-time transfer function (use d2c to convert a discrete-time system to continuous time).");
    }
    if !(t > 0.0 && t.is_finite()) {
        bail!("サンプル時間は正の数にしてください。", "The sample time must be positive.");
    }
    check_proper(g)?;
    match method {
        Method::Zoh | Method::Foh => hold(g, t, method == Method::Foh),
        Method::Tustin(w) => tustin(g, t, w),
        Method::Matched => matched_c2d(g, t),
    }
}

fn hold(g: &Tf, t: f64, first_order: bool) -> Result<Tf> {
    let ss = tf2ss(&g.num, &g.den)?;
    let n = ss.a.rows;
    if n == 0 {
        return Ok(Tf::gain(ss.d, Some(t)));
    }
    // em = [[A T, B T, 0], [0, 0, I], [0, 0, 0]]（zoh は左上の (n+1)×(n+1) だけ）
    let size = if first_order { n + 2 } else { n + 1 };
    let mut em = Array::zeros(size, size);
    for i in 0..n {
        for j in 0..n {
            em.data[j * size + i] = ss.a.get(i, j) * t;
        }
        em.data[n * size + i] = ss.b.data[i] * t;
    }
    if first_order {
        em.data[(n + 1) * size + n] = 1.0;
    }
    let e = linalg::expm(&em)?;
    let phi = block(&e, 0, 0, n, n);
    let gamma1 = block(&e, 0, n, n, 1);
    let (b, d) = if first_order {
        let gamma2 = block(&e, 0, n + 1, n, 1);
        // bd = Γ1 − Γ2 + Φ Γ2、dd = D + C Γ2
        let phi_gamma2 = linalg::matmul(&phi, &gamma2);
        let b = Array::num(n, 1, (0..n).map(|i| gamma1.data[i] - gamma2.data[i] + phi_gamma2.data[i]).collect());
        let d = ss.d + (0..n).map(|i| ss.c.data[i] * gamma2.data[i]).sum::<f64>();
        (b, d)
    } else {
        (gamma1, ss.d)
    };
    let (num, den) = ss2tf(&StateSpace { a: phi, b, c: ss.c, d })?;
    monic(num, den, Some(t))
}

// Σ p_i x^i·(a(x))^i·(b(x))^{n−i}（p は降べき、次数 n で数える）。s = k(z−1)/(z+1) などの代入に使う
fn substitute(p: &[f64], n: usize, top: &[f64], bottom: &[f64]) -> Vec<f64> {
    let degree = p.len() - 1;
    let mut out = vec![0.0];
    for (i, &c) in p.iter().enumerate() {
        let power = degree - i;
        let mut term = vec![c];
        for _ in 0..power {
            term = poly::multiply(&term, top);
        }
        for _ in 0..n - power {
            term = poly::multiply(&term, bottom);
        }
        out = poly::add(&out, &term, 1.0);
    }
    out
}

fn tustin_k(t: f64, prewarp: Option<f64>) -> Result<f64> {
    match prewarp {
        None => Ok(2.0 / t),
        Some(w) => {
            if !(w > 0.0 && w < std::f64::consts::PI / t) {
                bail!("prewarp の角周波数は 0 より大きく π/Ts より小さくしてください。", "The prewarp frequency must be larger than 0 and smaller than π/Ts.");
            }
            Ok(w / (w * t / 2.0).tan())
        }
    }
}

fn tustin(g: &Tf, t: f64, prewarp: Option<f64>) -> Result<Tf> {
    let k = tustin_k(t, prewarp)?;
    let n = g.den.len() - 1;
    // s = k(z − 1)/(z + 1): 分子と分母に (z + 1)^n を掛ける
    let num = substitute(&g.num, n, &[k, -k], &[1.0, 1.0]);
    let den = substitute(&g.den, n, &[k, -k], &[1.0, 1.0]);
    monic(num, den, Some(t))
}

// x0 での値が 0 でも無限大でもない、ゲインをそろえる点（連続は実数の s、離散はそれに対応する z = e^{sT}）
fn gain_point(g: &Tf, t: f64) -> f64 {
    let ok = |s: f64| {
        let v = g.eval(C64::new(s, 0.0));
        v.norm() > 0.0 && v.re.is_finite()
    };
    [0.0, 0.1 / t, -0.1 / t, 0.5 / t].into_iter().find(|&s| ok(s)).unwrap_or(0.1 / t)
}

fn matched_c2d(g: &Tf, t: f64) -> Result<Tf> {
    let map = |r: Vec<C64>| r.into_iter().map(|s| (s * t).exp()).collect::<Vec<_>>();
    let poles = map(g.poles()?);
    let mut zeros = if poly::is_zero(&g.num) { Vec::new() } else { map(g.zeros()?) };
    // 無限遠の零点（相対次数ぶん）のうち、1 つを残して z = −1 に置く
    let excess = g.relative_degree().max(0) as usize;
    zeros.extend(std::iter::repeat_n(C64::new(-1.0, 0.0), excess.saturating_sub(1)));
    let num = poly::real_from_roots(&zeros);
    let den = poly::real_from_roots(&poles);
    let s0 = gain_point(g, t);
    let z0 = C64::new((s0 * t).exp(), 0.0);
    let k = g.eval(C64::new(s0, 0.0)).re / (poly::eval(&num, z0) / poly::eval(&den, z0)).re;
    if poly::is_zero(&g.num) {
        return Ok(Tf::gain(0.0, Some(t)));
    }
    monic(poly::scale(&num, k), den, Some(t))
}

/// d2c(Gd, method)
pub fn d2c(g: &Tf, method: Method) -> Result<Tf> {
    let Some(t) = g.ts else { bail!("d2c には離散時間の伝達関数を渡してください（連続時間の系を離散時間にするのは c2d）。", "d2c needs a discrete-time transfer function (use c2d to convert a continuous-time system to discrete time).") };
    check_proper(g)?;
    match method {
        Method::Zoh => zoh_d2c(g, t),
        Method::Tustin(w) => {
            let k = tustin_k(t, w)?;
            let n = g.den.len() - 1;
            // z = (k + s)/(k − s): 分子と分母に (k − s)^n を掛ける
            let num = substitute(&g.num, n, &[1.0, k], &[-1.0, k]);
            let den = substitute(&g.den, n, &[1.0, k], &[-1.0, k]);
            monic(num, den, None)
        }
        Method::Matched => matched_d2c(g, t),
        Method::Foh => bail!("d2c で使える方法は 'zoh'、'tustin'、'prewarp'、'matched' です。", "The methods for d2c are 'zoh', 'tustin', 'prewarp' and 'matched'."),
    }
}

// s = log(z)/T。z = 0 や負の実軸の上の z は写せない
fn log_map(z: C64, t: f64, what: &str) -> Result<C64> {
    if z.norm() == 0.0 || (z.re < 0.0 && z.im.abs() <= 1e-12 * z.norm()) {
        bail!("{what} {} は z = 0 か負の実軸の上にあるので、連続時間に写せません。", "The {what} {} is at z = 0 or on the negative real axis, so it cannot be mapped to continuous time.", crate::display::fmt_g(z.re, 5));
    }
    Ok(z.ln() / t)
}

fn zoh_d2c(g: &Tf, t: f64) -> Result<Tf> {
    let gd = monic(g.num.clone(), g.den.clone(), Some(t))?;
    let n = gd.den.len() - 1;
    if n == 0 {
        return Ok(Tf::gain(gd.num[0], None));
    }
    let poles: Vec<C64> = gd.poles()?.into_iter().map(|z| log_map(z, t, pick("極", "pole"))).collect::<Result<_>>()?;
    if !poly::conjugate_pairs(&poles) {
        bail!("極が共役の組にならないので、連続時間の実数の伝達関数にできません。", "The poles do not form conjugate pairs, so there is no real continuous-time transfer function.");
    }
    let den = poly::real_from_roots(&poles);
    // 分子の基底 s^k（k = 0..n）を zoh で離散化した分子を並べ、Gd の分子に合う係数を解く
    let columns: Vec<Vec<f64>> = (0..=n)
        .map(|k| {
            let mut basis = vec![1.0];
            basis.extend(std::iter::repeat_n(0.0, k));
            let discrete = c2d(&Tf::new(basis, den.clone(), None)?, t, Method::Zoh)?;
            let mut num = discrete.num.clone();
            while num.len() < n + 1 {
                num.insert(0, 0.0);
            }
            Ok(num)
        })
        .collect::<Result<_>>()?;
    let mut target = gd.num.clone();
    while target.len() < n + 1 {
        target.insert(0, 0.0);
    }
    let matrix = Array::num(n + 1, n + 1, columns.into_iter().flatten().collect());
    let (c, _) = linalg::solve(&matrix, &Array::num(n + 1, 1, target));
    // 係数 c_k は s^k の係数（昇べき）なので、降べきに並べ直す
    let largest = c.data.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let num: Vec<f64> = c.data.iter().rev().map(|&x| if x.abs() <= 1e-10 * largest { 0.0 } else { x }).collect();
    monic(num, den, None)
}

fn matched_d2c(g: &Tf, t: f64) -> Result<Tf> {
    let poles: Vec<C64> = g.poles()?.into_iter().map(|z| log_map(z, t, pick("極", "pole"))).collect::<Result<_>>()?;
    // z = −1 の零点は、無限遠の零点として捨てる
    let zeros: Vec<C64> = g
        .zeros()?
        .into_iter()
        .filter(|z| (*z + 1.0).norm() > 1e-9)
        .map(|z| log_map(z, t, pick("零点", "zero")))
        .collect::<Result<_>>()?;
    if !poly::conjugate_pairs(&poles) || !poly::conjugate_pairs(&zeros) {
        bail!("極や零点が共役の組にならないので、連続時間の実数の伝達関数にできません。", "The poles or zeros do not form conjugate pairs, so there is no real continuous-time transfer function.");
    }
    if poly::is_zero(&g.num) {
        return Ok(Tf::gain(0.0, None));
    }
    let num = poly::real_from_roots(&zeros);
    let den = poly::real_from_roots(&poles);
    let gc = Tf::new(num.clone(), den.clone(), None)?;
    let s0 = gain_point(&gc, t);
    let z0 = C64::new((s0 * t).exp(), 0.0);
    let k = g.eval(z0).re / gc.eval(C64::new(s0, 0.0)).re;
    monic(poly::scale(&num, k), den, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tf(num: &[f64], den: &[f64], ts: Option<f64>) -> Tf {
        Tf::new(num.to_vec(), den.to_vec(), ts).unwrap()
    }

    #[test]
    fn first_order_zoh() {
        // 1/(s+1)、T = 0.1: (1 − e^{−0.1})/(z − e^{−0.1})
        let gd = c2d(&tf(&[1.0], &[1.0, 1.0], None), 0.1, Method::Zoh).unwrap();
        let a = (-0.1f64).exp();
        assert!((gd.num[0] - (1.0 - a)).abs() < 1e-15 && (gd.den[1] + a).abs() < 1e-15, "{gd:?}");
        let back = d2c(&gd, Method::Zoh).unwrap();
        assert!((back.num[0] - 1.0).abs() < 1e-12 && (back.den[1] - 1.0).abs() < 1e-12, "{back:?}");
    }

    #[test]
    fn substitution() {
        // s = 20(z−1)/(z+1) を 1/(s+1) に: (z+1)/(21z − 19)
        let gd = tustin(&tf(&[1.0], &[1.0, 1.0], None), 0.1, None).unwrap();
        assert!((gd.num[0] - 1.0 / 21.0).abs() < 1e-15 && (gd.den[1] + 19.0 / 21.0).abs() < 1e-15, "{gd:?}");
    }
}
