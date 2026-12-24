// 関数を受け取る数値計算（fzero、fminsearch、integral）。

use super::core::{call_function, call_scalar};
use super::{Builtin, array, arity, is_text, number, text};
use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::value::{Array, C64, Value};
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[("fzero", fzero), ("fminsearch", fminsearch), ("integral", integral)];

fn call_at(interp: &mut Interp, f: &Value, x: f64, what: &str) -> Result<f64> {
    call_scalar(interp, f, vec![Array::scalar(x).into()], what)
}

// ==== fzero ====

// x = fzero(f, x0)、fzero(f, [a b])、[x, fval, exitflag] = fzero(…)
fn fzero(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("fzero", &args, 2, 3)?;
    let f = &args[0];
    let x0 = array(&args, 1)?;
    let (a, b, fa, fb) = match x0.numel() {
        2 => {
            let (a, b) = (x0.data[0], x0.data[1]);
            let (fa, fb) = (call_at(interp, f, a, "fzero")?, call_at(interp, f, b, "fzero")?);
            if fa.signum() == fb.signum() && fa != 0.0 && fb != 0.0 {
                bail!("fzero の区間 [{}, {}] の両端で、関数の符号が同じです（{} と {}）。", "The function has the same sign at both ends of the interval [{}, {}] in fzero ({} and {}).", fmt_g(a, 5), fmt_g(b, 5), fmt_g(fa, 4), fmt_g(fb, 4));
            }
            (a, b, fa, fb)
        }
        1 => bracket(interp, f, x0.data[0])?,
        _ => bail!("fzero の初期値はスカラーか、区間 [a b] にしてください。", "The initial value in fzero must be a scalar or an interval [a b]."),
    };
    let x = if fa == 0.0 {
        a
    } else if fb == 0.0 {
        b
    } else {
        brent(interp, f, a, b, fa, fb)?
    };
    let mut out = vec![Array::scalar(x).into()];
    if nargout >= 2 {
        out.push(Array::scalar(call_at(interp, f, x, "fzero")?).into());
    }
    if nargout >= 3 {
        out.push(Array::scalar(1.0).into());
    }
    Ok(out)
}

// x0 から区間を広げていき、符号が変わる区間を探す（MATLAB と同じく、幅を √2 倍ずつ）
fn bracket(interp: &mut Interp, f: &Value, x0: f64) -> Result<(f64, f64, f64, f64)> {
    let f0 = call_at(interp, f, x0, "fzero")?;
    if f0 == 0.0 {
        return Ok((x0, x0, 0.0, 0.0));
    }
    let mut dx = if x0 != 0.0 { x0.abs() / 50.0 } else { 1.0 / 50.0 };
    for _ in 0..2000 {
        interp.check_interrupt()?;
        dx *= std::f64::consts::SQRT_2;
        let (a, b) = (x0 - dx, x0 + dx);
        let (fa, fb) = (call_at(interp, f, a, "fzero")?, call_at(interp, f, b, "fzero")?);
        if !fa.is_finite() || !fb.is_finite() || !a.is_finite() || !b.is_finite() {
            break;
        }
        if fa.signum() != f0.signum() {
            return Ok((a, x0, fa, f0));
        }
        if fb.signum() != f0.signum() {
            return Ok((x0, b, f0, fb));
        }
    }
    bail!("fzero で、初期値 {x0} の近くに関数の符号が変わる区間が見つかりません。区間 [a b] を指定してください。", "fzero found no sign change near the initial value {x0}. Give an interval [a b].");
}

// ブレント法（Forsythe, Malcolm, Moler の zeroin）
fn brent(interp: &mut Interp, f: &Value, a: f64, b: f64, fa: f64, fb: f64) -> Result<f64> {
    let (mut a, mut b, mut fa, mut fb) = (a, b, fa, fb);
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..1000 {
        interp.check_interrupt()?;
        if (fb > 0.0) == (fc > 0.0) {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol = 2.0 * f64::EPSILON * b.abs();
        let m = 0.5 * (c - b);
        if m.abs() <= tol || fb == 0.0 {
            return Ok(b);
        }
        if e.abs() < tol || fa.abs() <= fb.abs() {
            d = m;
            e = m;
        } else {
            let s = fb / fa;
            let (mut p, mut q) = if a == c {
                (2.0 * m * s, 1.0 - s)
            } else {
                let q = fa / fc;
                let r = fb / fc;
                (s * (2.0 * m * q * (q - r) - (b - a) * (r - 1.0)), (q - 1.0) * (r - 1.0) * (s - 1.0))
            };
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            if 2.0 * p < 3.0 * m * q - (tol * q).abs() && p < (0.5 * e * q).abs() {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = m;
            }
        }
        a = b;
        fa = fb;
        b += if d.abs() > tol { d } else { tol.copysign(m) };
        fb = call_at(interp, f, b, "fzero")?;
    }
    Ok(b)
}

// ==== fminsearch ====

// x = fminsearch(f, x0)、[x, fval] = fminsearch(…)。MATLAB と同じネルダー–ミード法
fn fminsearch(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("fminsearch", &args, 2, 3)?;
    let f = &args[0];
    let x0 = array(&args, 1)?.clone();
    let n = x0.numel();
    if n == 0 {
        bail!("fminsearch の初期値が空です。", "The initial value in fminsearch is empty.");
    }
    let (tol_x, tol_f): (f64, f64) = (1e-4, 1e-4);
    let (max_iter, max_evals) = (200 * n, 200 * n);
    let point = |v: &[f64]| -> Value { Array::num(x0.rows, x0.cols, v.to_vec()).into() };
    let evals = std::cell::Cell::new(0);
    let eval = |interp: &mut Interp, v: &[f64]| -> Result<f64> {
        evals.set(evals.get() + 1);
        call_scalar(interp, f, vec![point(v)], "fminsearch")
    };
    // 初期の単体: x0 と、各座標を 5% ずらした点（0 なら 0.00025）
    let mut simplex: Vec<(Vec<f64>, f64)> = Vec::with_capacity(n + 1);
    simplex.push((x0.data.clone(), eval(interp, &x0.data)?));
    for j in 0..n {
        let mut y = x0.data.clone();
        y[j] = if y[j] != 0.0 { 1.05 * y[j] } else { 0.00025 };
        let fy = eval(interp, &y)?;
        simplex.push((y, fy));
    }
    let sort = |s: &mut Vec<(Vec<f64>, f64)>| s.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    sort(&mut simplex);
    let mut iterations = 1;
    let along = |a: &[f64], b: &[f64], t: f64| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x + t * (y - x)).collect() };
    while iterations < max_iter && evals.get() < max_evals {
        interp.check_interrupt()?;
        let best = &simplex[0];
        let f_spread = simplex[1..].iter().map(|(_, fv)| (best.1 - fv).abs()).fold(0.0, f64::max);
        let x_spread = simplex[1..]
            .iter()
            .flat_map(|(v, _)| v.iter().zip(&best.0).map(|(a, b)| (a - b).abs()))
            .fold(0.0, f64::max);
        let best_max = best.0.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if f_spread <= tol_f.max(10.0 * eps(best.1)) && x_spread <= tol_x.max(10.0 * eps(best_max)) {
            break;
        }
        // 最悪の点を除いた重心
        let mut centroid = vec![0.0; n];
        for (v, _) in &simplex[..n] {
            centroid.iter_mut().zip(v).for_each(|(c, x)| *c += x / n as f64);
        }
        let (worst, f_worst) = simplex[n].clone();
        let reflected = along(&centroid, &worst, -1.0);
        let f_reflected = eval(interp, &reflected)?;
        if f_reflected < simplex[0].1 {
            let expanded = along(&centroid, &worst, -2.0);
            let f_expanded = eval(interp, &expanded)?;
            simplex[n] = if f_expanded < f_reflected { (expanded, f_expanded) } else { (reflected, f_reflected) };
        } else if f_reflected < simplex[n - 1].1 {
            simplex[n] = (reflected, f_reflected);
        } else {
            let (contracted, f_contracted, accept) = if f_reflected < f_worst {
                let c = along(&centroid, &worst, -0.5);
                let fc = eval(interp, &c)?;
                let ok = fc <= f_reflected;
                (c, fc, ok)
            } else {
                let c = along(&centroid, &worst, 0.5);
                let fc = eval(interp, &c)?;
                let ok = fc < f_worst;
                (c, fc, ok)
            };
            if accept {
                simplex[n] = (contracted, f_contracted);
            } else {
                // 最良の点に向かって縮める
                let best = simplex[0].0.clone();
                for vertex in simplex[1..].iter_mut() {
                    let shrunk = along(&best, &vertex.0, 0.5);
                    let fs = eval(interp, &shrunk)?;
                    *vertex = (shrunk, fs);
                }
            }
        }
        sort(&mut simplex);
        iterations += 1;
    }
    let (x, fx) = simplex.swap_remove(0);
    let mut out = vec![point(&x)];
    if nargout >= 2 {
        out.push(Array::scalar(fx).into());
    }
    Ok(out)
}

fn eps(x: f64) -> f64 {
    let x = x.abs();
    if !x.is_finite() { f64::NAN } else if x == 0.0 { f64::from_bits(1) } else { f64::from_bits(x.to_bits() + 1) - x }
}

// ==== integral ====

// 15 点のガウス–クロンロッド則（区間 [-1, 1]）。XGK[1]、XGK[3]、XGK[5]、XGK[7] が 7 点のガウス則の点
const XGK: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_5,
    0.0,
];
const WGK: [f64; 8] = [
    0.022_935_322_010_529_22,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_18,
    0.140_653_259_715_525_92,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_83,
];
const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

// 無限の区間を [0, 1] か [-1, 1] に写す変数変換
#[derive(Clone, Copy)]
enum Map {
    Finite,
    // x = a + t/(1 − t)
    Upper(f64),
    // x = b − t/(1 − t)（t が 0 から 1 へ行くと x は b から −Inf へ。dx の符号と積分の向きの逆転が打ち消し合う）
    Lower(f64),
    // x = t/(1 − t²)
    Both,
}

impl Map {
    fn apply(self, t: f64) -> (f64, f64) {
        match self {
            Map::Finite => (t, 1.0),
            Map::Upper(a) => (a + t / (1.0 - t), 1.0 / ((1.0 - t) * (1.0 - t))),
            Map::Lower(b) => (b - t / (1.0 - t), 1.0 / ((1.0 - t) * (1.0 - t))),
            Map::Both => (t / (1.0 - t * t), (1.0 + t * t) / ((1.0 - t * t) * (1.0 - t * t))),
        }
    }
}

struct Interval {
    a: f64,
    b: f64,
    value: C64,
    error: f64,
}

// 区間 [a, b]（変換後の変数）で、15 点をまとめて関数に渡して積分する
fn gauss_kronrod(interp: &mut Interp, f: &Value, map: Map, a: f64, b: f64) -> Result<Interval> {
    let center = 0.5 * (a + b);
    let half = 0.5 * (b - a);
    let mut nodes = Vec::with_capacity(15);
    nodes.extend(XGK[..7].iter().map(|x| center - half * x));
    nodes.push(center);
    nodes.extend(XGK[..7].iter().rev().map(|x| center + half * x));
    let (xs, jacobians): (Vec<f64>, Vec<f64>) = nodes.iter().map(|&t| map.apply(t)).unzip();
    let hint = pick("integral の関数は、ベクトルを受けて同じ大きさのベクトルを返すようにしてください（* / ^ の代わりに .* ./ .^ を使います）", "The function in integral must take a vector and return a vector of the same size (use .* ./ .^ instead of * / ^)");
    let values = call_function(interp, f, vec![Array::row(xs).into()], 1).map_err(|mut e| {
        if !e.interrupted {
            e.message = crate::tr!("{}\n{hint}。", "{}\n{hint}.", e.message);
        }
        e
    })?;
    let Some(value) = values.into_iter().next() else { bail!("integral の関数が値を返しません。", "The function in integral returns no value.") };
    let y = value.array()?;
    if y.numel() != 15 {
        bail!("{hint}（15 個の点に {} 個の値を返しました）。", "{hint} (it returned {} values for 15 points).", y.numel());
    }
    let fy: Vec<C64> = (0..15).map(|i| y.c(i) * jacobians[i]).collect();
    let weight = |k: usize| WGK[k.min(14 - k)];
    let kronrod: C64 = (0..15).map(|i| fy[i] * weight(i)).sum();
    // ガウス則の点は、左から 2、4、6 番目（0 始まりで 1、3、5）、中央、右から同じ
    let gauss: C64 = fy[1] * WG[0] + fy[3] * WG[1] + fy[5] * WG[2] + fy[7] * WG[3] + fy[9] * WG[2] + fy[11] * WG[1] + fy[13] * WG[0];
    let value = kronrod * half;
    let error = ((kronrod - gauss) * half).norm();
    if !value.re.is_finite() || !value.im.is_finite() {
        bail!("integral で、関数の値が Inf か NaN になりました（区間の端に特異点があるかもしれません）。", "The function in integral returned Inf or NaN (there may be a singularity at an end of the interval).");
    }
    Ok(Interval { a, b, value, error })
}

// q = integral(f, a, b)、integral(f, a, b, 'RelTol', r, 'AbsTol', t)
fn integral(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("integral", &args, 3, usize::MAX)?;
    let f = &args[0];
    let mut a = number(array(&args, 1)?, pick("integral の下端", "the lower limit in integral"))?;
    let mut b = number(array(&args, 2)?, pick("integral の上端", "the upper limit in integral"))?;
    let (mut rel_tol, mut abs_tol) = (1e-6, 1e-10);
    let mut k = 3;
    while k < args.len() {
        if !is_text(&args[k]) || k + 1 >= args.len() {
            bail!("integral のオプションは、'RelTol', 値 のように名前と値の組で指定してください。", "Give the options of integral as name-value pairs, like 'RelTol', value.");
        }
        let name = text(&args[k], "")?;
        let value = number(array(&args, k + 1)?, &name)?;
        match name.to_lowercase().as_str() {
            "reltol" => rel_tol = value,
            "abstol" => abs_tol = value,
            _ => bail!("integral のオプション「{name}」は使えません（RelTol、AbsTol）。", "Unknown option '{name}' for integral (RelTol, AbsTol)."),
        }
        k += 2;
    }
    if a == b {
        return Ok(vec![Array::scalar(0.0).into()]);
    }
    let sign = if a > b {
        std::mem::swap(&mut a, &mut b);
        -1.0
    } else {
        1.0
    };
    let (map, lo, hi) = match (a.is_finite(), b.is_finite()) {
        (true, true) => (Map::Finite, a, b),
        (true, false) => (Map::Upper(a), 0.0, 1.0),
        (false, true) => (Map::Lower(b), 0.0, 1.0),
        (false, false) => (Map::Both, -1.0, 1.0),
    };
    // 最初は 10 個に分ける（MATLAB と同じ）
    let mut intervals = Vec::new();
    for i in 0..10 {
        let (x0, x1) = (lo + (hi - lo) * i as f64 / 10.0, lo + (hi - lo) * (i + 1) as f64 / 10.0);
        intervals.push(gauss_kronrod(interp, f, map, x0, x1)?);
    }
    const MAX_INTERVALS: usize = 650;
    loop {
        interp.check_interrupt()?;
        let total: C64 = intervals.iter().map(|s| s.value).sum();
        let error: f64 = intervals.iter().map(|s| s.error).sum();
        if error <= abs_tol.max(rel_tol * total.norm()) {
            break;
        }
        if intervals.len() >= MAX_INTERVALS {
            interp.warn(tr!("integral の誤差が許容誤差に届きませんでした（誤差の見積もり {error:.2e}）。", "integral did not reach the tolerance (estimated error {error:.2e})."));
            break;
        }
        // 誤差が最も大きい区間を 2 つに分ける
        let worst = (0..intervals.len())
            .max_by(|&i, &j| intervals[i].error.partial_cmp(&intervals[j].error).unwrap_or(std::cmp::Ordering::Equal))
            .expect("区間がある");
        let Interval { a: x0, b: x1, .. } = intervals.swap_remove(worst);
        let mid = 0.5 * (x0 + x1);
        intervals.push(gauss_kronrod(interp, f, map, x0, mid)?);
        intervals.push(gauss_kronrod(interp, f, map, mid, x1)?);
    }
    let total: C64 = intervals.iter().map(|s| s.value).sum::<C64>() * sign;
    Ok(vec![Array::complex_scalar(total).into()])
}
