// 周波数応答の計算（ボード線図・ナイキスト線図の点、安定余裕、帯域幅）。
//
// 周波数応答は s = jω（離散時間は z = e^{jωTs}）を代入して直接求める。
// 位相は隣の点との差が ±180° 以内になるようにつなぐ。始まりの周回は、低い周波数での形 G ≈ c·s^k（離散時間は c·(z − 1)^k）
// から決める（例: 1/s² は +180° ではなく −180° から始まる）。
// ゲインや位相が決まった値をとる周波数（安定余裕・帯域幅）は、格子の上で探さずに多項式の根として求める
// （連続時間は ω の多項式、離散時間は x = cos ωTs の多項式）。

use std::f64::consts::PI;

use crate::control::Tf;
use crate::error::{Result, bail};
use crate::polynomial as poly;
use crate::value::C64;

/// ボード線図の 1 decade あたりの点の数
pub const BODE_POINTS_PER_DECADE: f64 = 80.0;
/// ナイキスト線図の 1 decade あたりの点の数（減衰の小さい系では共振の近くで位相が急に回るので、細かくする）
pub const NYQUIST_POINTS_PER_DECADE: f64 = 400.0;
// 位相の周回を決めるために、最初の周波数より低い側へさかのぼる decade 数
const LEAD_IN_DECADES: f64 = 3.0;

/// min から max まで、対数で等間隔の点（両端を含む）
pub fn logspace(min: f64, max: f64, per_decade: f64) -> Vec<f64> {
    let (a, b) = (min.log10(), max.log10());
    let count = ((b - a) * per_decade).round().max(1.0) as usize;
    (0..=count).map(|i| 10f64.powf(a + (b - a) * i as f64 / count as f64)).collect()
}

// 極と零点の角周波数（離散時間は s = log(z)/Ts に写す）。原点（z = 1）と z = 0 は除く
fn break_frequencies(g: &Tf) -> Result<Vec<f64>> {
    let mut roots = g.poles()?;
    roots.extend(g.zeros()?);
    Ok(roots
        .into_iter()
        .map(|r| match g.ts {
            Some(t) => (r.ln() / t).norm(),
            None => r.norm(),
        })
        .filter(|w| w.is_finite() && *w > 1e-8)
        .collect())
}

/// 指定がないときの周波数の範囲。極と零点の角周波数の 1 decade 外側まで（離散時間は π/Ts まで）
pub fn auto_range(systems: &[&Tf]) -> Result<(f64, f64)> {
    let mut ws = Vec::new();
    for g in systems {
        ws.extend(break_frequencies(g)?);
    }
    let lo = ws.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = ws.iter().copied().fold(0.0, f64::max);
    let (lo, hi) = if ws.is_empty() { (1.0, 1.0) } else { (lo, hi) };
    let mut wmin = 10f64.powf(lo.log10().floor() - 1.0);
    let mut wmax = 10f64.powf(hi.log10().ceil() + 1.0);
    if systems.iter().all(|g| g.is_discrete()) {
        wmax = systems.iter().filter_map(|g| g.ts).map(|t| PI / t).fold(0.0, f64::max);
        wmin = wmin.min(wmax / 100.0);
    }
    Ok((wmin, wmax))
}

/// その系で描く周波数（離散時間は π/Ts まで）
pub fn grid(g: &Tf, (wmin, wmax): (f64, f64), per_decade: f64) -> Vec<f64> {
    let top = match g.ts {
        Some(t) => wmax.min(PI / t),
        None => wmax,
    };
    logspace(wmin.min(top / 10.0), top, per_decade)
}

/// 周波数を確かめる（正の有限の数）
pub fn check_frequencies(w: &[f64]) -> Result<()> {
    if w.iter().any(|x| !x.is_finite() || *x < 0.0) {
        bail!("周波数は 0 以上の有限の数にしてください。", "Frequencies must be finite and nonnegative.");
    }
    Ok(())
}

// x0 にある根の数と、それを除いた多項式の x0 での値
fn split_at(p: &[f64], x0: f64) -> (usize, f64) {
    let mut p = poly::trim(p);
    let mut k = 0;
    loop {
        let value = poly::eval(&p, C64::new(x0, 0.0)).re;
        let scale: f64 = p.iter().map(|c| c.abs()).sum();
        if p.len() > 1 && value.abs() <= 1e-10 * scale {
            p = poly::divide(&p, &[1.0, -x0]).expect("1 次式で割れる").0;
            k += 1;
        } else {
            return (k, value);
        }
    }
}

/// 低い周波数での位相 [deg]。G ≈ c·s^k なら 90k°（c < 0 なら 180° を足す）
fn low_frequency_phase(g: &Tf) -> f64 {
    let x0 = if g.is_discrete() { 1.0 } else { 0.0 };
    let (kn, vn) = split_at(&g.num, x0);
    let (kd, vd) = split_at(&g.den, x0);
    let sign = if vn / vd < 0.0 { 180.0 } else { 0.0 };
    90.0 * (kn as f64 - kd as f64) + sign
}

// prev に近い周回の位相にする（差が ±180° 以内）
fn continue_phase(raw: f64, prev: f64) -> f64 {
    let step = raw - prev;
    prev + step - 360.0 * (step / 360.0).round()
}

/// 周波数応答の値と、つないだ位相 [deg]。値が 0・無限大の点の位相は NaN
pub fn response(g: &Tf, w: &[f64]) -> Result<(Vec<C64>, Vec<f64>)> {
    check_frequencies(w)?;
    let values: Vec<C64> = w.iter().map(|&x| g.freq(x)).collect();
    if poly::is_zero(&g.num) {
        return Ok((values, vec![0.0; w.len()]));
    }
    let start = low_frequency_phase(g);
    // 最初の正の周波数まで、極と零点より十分低い所からたどって周回を決める
    let mut prev = start;
    if let Some(&first) = w.iter().find(|x| **x > 0.0) {
        let lowest = break_frequencies(g)?.into_iter().fold(first, f64::min);
        let from = lowest / 10f64.powf(LEAD_IN_DECADES);
        for x in logspace(from, first, BODE_POINTS_PER_DECADE) {
            let v = g.freq(x);
            if v.norm() > 0.0 && v.re.is_finite() && v.im.is_finite() {
                prev = continue_phase(v.arg().to_degrees(), prev);
            }
        }
    }
    let phase = values
        .iter()
        .zip(w)
        .map(|(v, &x)| {
            let ok = v.norm() > 0.0 && v.re.is_finite() && v.im.is_finite();
            if !ok {
                return f64::NAN;
            }
            if x == 0.0 {
                return start;
            }
            prev = continue_phase(v.arg().to_degrees(), prev);
            prev
        })
        .collect();
    Ok((values, phase))
}

// ==== 多項式の根として求める周波数 ====

/// p(s) に s = jω を代入した実部と虚部（ω の降べきの多項式）
fn split_jw(p: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = p.len();
    let (mut re, mut im) = (vec![0.0; n], vec![0.0; n]);
    for (i, &c) in p.iter().enumerate() {
        match (n - 1 - i) % 4 {
            0 => re[i] = c,
            1 => im[i] = c,
            2 => re[i] = -c,
            _ => im[i] = -c,
        }
    }
    (re, im)
}

fn square(p: &[f64]) -> Vec<f64> {
    poly::multiply(p, p)
}

// [lo, hi] にある実数の根（重根は 1 つにまとめる）。ニュートン法で磨く
fn real_roots(q: &[f64], lo: f64, hi: f64) -> Result<Vec<f64>> {
    let q = poly::trim(q);
    if poly::is_zero(&q) {
        return Ok(Vec::new());
    }
    let derivative: Vec<f64> = q[..q.len() - 1].iter().enumerate().map(|(i, c)| c * (q.len() - 1 - i) as f64).collect();
    let mut out: Vec<f64> = Vec::new();
    for r in poly::roots_real(&q)? {
        if r.im.abs() > 1e-6 * r.norm().max(1.0) {
            continue;
        }
        let mut x = r.re;
        for _ in 0..20 {
            let d = poly::eval(&derivative, C64::new(x, 0.0)).re;
            if d == 0.0 {
                break;
            }
            let step = poly::eval(&q, C64::new(x, 0.0)).re / d;
            if !step.is_finite() || step.abs() > 1e-3 * x.abs().max(1.0) {
                break;
            }
            x -= step;
            if step.abs() <= 1e-15 * x.abs().max(1.0) {
                break;
            }
        }
        let tolerance = 1e-9 * x.abs().max(1.0);
        if x >= lo - tolerance && x <= hi + tolerance {
            out.push(x.clamp(lo, hi));
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (*a - *b).abs() <= 1e-7 * a.abs().max(1.0));
    Ok(out)
}

// 降べきの係数を昇べきにする（z^k の係数が [k] に来る）
fn ascending(p: &[f64]) -> Vec<f64> {
    p.iter().rev().copied().collect()
}

// 相関 Σ_k a[k+m]·b[k]（m は −(len b − 1) から len a − 1 まで）
fn correlation(a: &[f64], b: &[f64], m: isize) -> f64 {
    (0..b.len() as isize).filter_map(|k| a.get((k + m) as usize).filter(|_| k + m >= 0).map(|x| x * b[k as usize])).sum()
}

// Σ c[m]·T_m(x)（第 1 種チェビシェフ多項式）または Σ c[m]·U_{m}(x)（第 2 種）を、x の降べきの多項式にする
fn chebyshev(c: &[f64], second_kind: bool) -> Vec<f64> {
    let (mut prev, mut cur) = (vec![1.0], if second_kind { vec![2.0, 0.0] } else { vec![1.0, 0.0] });
    let mut sum = vec![0.0];
    for (m, &coefficient) in c.iter().enumerate() {
        let basis = match m {
            0 => vec![1.0],
            1 => cur.clone(),
            _ => {
                let next = poly::add(&poly::multiply(&[2.0, 0.0], &cur), &prev, -1.0);
                prev = std::mem::replace(&mut cur, next);
                cur.clone()
            }
        };
        sum = poly::add(&sum, &poly::scale(&basis, coefficient), 1.0);
    }
    sum
}

// 極の上（分母が、係数の大きさに比べて 0 とみなせる）か。丸めの誤差で有限の大きな値になる点を除く
fn on_pole(g: &Tf, w: f64) -> bool {
    let x = match g.ts {
        Some(t) => C64::from_polar(1.0, w * t),
        None => C64::new(0.0, w),
    };
    let scale = g.den.iter().rev().enumerate().map(|(k, c)| c.abs() * x.norm().powi(k as i32)).sum::<f64>();
    poly::eval(&g.den, x).norm() <= 1e-12 * scale
}

/// |G(jω)| = level となる周波数（0 以上、離散時間は π/Ts まで）
pub fn magnitude_crossings(g: &Tf, level: f64) -> Result<Vec<f64>> {
    let k2 = level * level;
    let candidates = match g.ts {
        None => {
            let (an, bn) = split_jw(&g.num);
            let (ad, bd) = split_jw(&g.den);
            let q = poly::add(&poly::add(&square(&an), &square(&bn), 1.0), &poly::scale(&poly::add(&square(&ad), &square(&bd), 1.0), k2), -1.0);
            real_roots(&q, 0.0, f64::INFINITY)?
        }
        Some(t) => {
            // |N(e^{jθ})|² = r0 + 2 Σ r_m cos mθ（r は自己相関）
            let (a, b) = (ascending(&g.num), ascending(&g.den));
            let n = a.len().max(b.len());
            let c: Vec<f64> = (0..n)
                .map(|m| {
                    let factor = if m == 0 { 1.0 } else { 2.0 };
                    factor * (correlation(&a, &a, m as isize) - k2 * correlation(&b, &b, m as isize))
                })
                .collect();
            real_roots(&chebyshev(&c, false), -1.0, 1.0)?.into_iter().map(|x| x.acos() / t).collect()
        }
    };
    let mut out: Vec<f64> = candidates.into_iter().filter(|&w| !on_pole(g, w) && g.freq(w).norm().is_finite()).collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

/// G(jω) が負の実数になる周波数（位相が −180° + 360°k。0 以上、離散時間は π/Ts まで）
pub fn phase_crossings(g: &Tf) -> Result<Vec<f64>> {
    let candidates: Vec<f64> = match g.ts {
        None => {
            // N(jω)·conj(D(jω)) の虚部が 0
            let (an, bn) = split_jw(&g.num);
            let (ad, bd) = split_jw(&g.den);
            let im = poly::add(&poly::multiply(&bn, &ad), &poly::multiply(&an, &bd), -1.0);
            real_roots(&im, 0.0, f64::INFINITY)?
        }
        Some(t) => {
            // Im N·conj(D) = Σ_{m≥1} (c_m − c_{−m}) sin mθ = sin θ · Σ (c_m − c_{−m}) U_{m−1}(cos θ)
            let (a, b) = (ascending(&g.num), ascending(&g.den));
            let n = a.len().max(b.len());
            let c: Vec<f64> = (1..n).map(|m| correlation(&a, &b, m as isize) - correlation(&a, &b, -(m as isize))).collect();
            let mut thetas: Vec<f64> = real_roots(&chebyshev(&c, true), -1.0, 1.0)?.into_iter().map(f64::acos).collect();
            thetas.extend([0.0, PI]);
            thetas.into_iter().map(|theta| theta / t).collect()
        }
    };
    let mut out: Vec<f64> = candidates
        .into_iter()
        .filter(|&w| {
            if on_pole(g, w) {
                return false;
            }
            let v = g.freq(w);
            v.re.is_finite() && v.im.is_finite() && v.re < 0.0 && v.im.abs() <= 1e-6 * v.norm()
        })
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (*a - *b).abs() <= 1e-7 * a.abs().max(1.0));
    Ok(out)
}

/// 位相を (−180°, 180°] に入れる
pub fn wrap180(deg: f64) -> f64 {
    let r = deg.rem_euclid(360.0);
    if r > 180.0 { r - 360.0 } else { r }
}

/// すべての安定余裕（allmargin）。ゲイン余裕は比（dB ではない）、位相余裕は度、むだ時間余裕は秒（離散時間はサンプル数）
#[derive(Debug, Clone, PartialEq)]
pub struct Margins {
    pub gain: Vec<(f64, f64)>,
    pub phase: Vec<(f64, f64)>,
    pub delay: Vec<(f64, f64)>,
    // 単位負帰還をかけた系が安定か
    pub stable: bool,
}

pub fn margins(g: &Tf) -> Result<Margins> {
    let gain = phase_crossings(g)?.into_iter().map(|w| (1.0 / g.freq(w).norm(), w)).collect();
    let crossovers = magnitude_crossings(g, 1.0)?;
    let phase: Vec<(f64, f64)> = crossovers.iter().map(|&w| (wrap180(g.freq(w).arg().to_degrees() + 180.0), w)).collect();
    let delay = phase
        .iter()
        .map(|&(pm, w)| {
            let mut rad = pm.to_radians();
            if rad < 0.0 {
                rad += 2.0 * PI;
            }
            let seconds = if w == 0.0 { f64::INFINITY } else { rad / w };
            (g.ts.map_or(seconds, |t| seconds / t), w)
        })
        .collect();
    let stable = g.feedback(&Tf::gain(1.0, g.ts), -1.0)?.is_stable()?;
    Ok(Margins { gain, phase, delay, stable })
}

/// margin の値: 最も小さい余裕（ゲイン余裕は |log Gm|、位相余裕は |Pm| で比べる）。なければ (Inf, NaN)
pub fn smallest(values: &[(f64, f64)], key: impl Fn(f64) -> f64) -> (f64, f64) {
    values
        .iter()
        .copied()
        .min_by(|a, b| key(a.0).partial_cmp(&key(b.0)).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((f64::INFINITY, f64::NAN))
}

/// 帯域幅: ゲインが直流ゲインから drop_db [dB] 下がる最初の周波数。直流ゲインが 0 か無限大なら NaN、下がらなければ Inf
pub fn bandwidth(g: &Tf, drop_db: f64) -> Result<f64> {
    let dc = g.dc_gain();
    if !dc.is_finite() || dc == 0.0 {
        return Ok(f64::NAN);
    }
    let level = dc.abs() * 10f64.powf(drop_db / 20.0);
    Ok(magnitude_crossings(g, level)?.into_iter().find(|&w| w > 0.0).unwrap_or(f64::INFINITY))
}

/// ナイキスト線図の表示範囲 [xmin, xmax, ymin, ymax]。−1 と原点を必ず含め、ω < 0 の部分（共役）も含める。
/// 大きさの上限は「最大値」と「中央値の 3 倍」の小さい方にして、積分器で無限遠へ伸びる部分だけを切る（loop-canvas と同じ）
pub fn nyquist_extent(curves: &[Vec<C64>]) -> [f64; 4] {
    const MEDIAN_FACTOR: f64 = 3.0;
    const MIN_LIMIT: f64 = 1.5;
    const PADDING: f64 = 0.1;
    let points: Vec<C64> = curves.iter().flatten().copied().filter(|v| v.re.is_finite() && v.im.is_finite()).collect();
    let mut magnitudes: Vec<f64> = points.iter().map(|v| v.norm()).collect();
    magnitudes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = magnitudes.get(magnitudes.len().saturating_sub(1) / 2).copied().unwrap_or(0.0);
    let largest = magnitudes.last().copied().unwrap_or(0.0);
    let limit = MIN_LIMIT.max(largest.min(MEDIAN_FACTOR * median));
    let (mut x0, mut x1, mut y0, mut y1) = (-1.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for v in points.iter().filter(|v| v.norm() <= limit) {
        x0 = x0.min(v.re);
        x1 = x1.max(v.re);
        y0 = y0.min(-v.im.abs());
        y1 = y1.max(v.im.abs());
    }
    let pad = PADDING * (x1 - x0).max(y1 - y0).max(1.0);
    [x0 - pad, x1 + pad, y0 - pad, y1 + pad]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tf(num: &[f64], den: &[f64], ts: Option<f64>) -> Tf {
        Tf::new(num.to_vec(), den.to_vec(), ts).unwrap()
    }

    #[test]
    fn phase_branches() {
        // 1/s² は −180° から、1/(s+1)^4 は 0° から −360° へ
        let (_, p) = response(&tf(&[1.0], &[1.0, 0.0, 0.0], None), &[1.0]).unwrap();
        assert!((p[0] + 180.0).abs() < 1e-9, "{p:?}");
        let (_, p) = response(&tf(&[1.0], &[1.0, 4.0, 6.0, 4.0, 1.0], None), &[1e-3, 1.0, 1e3]).unwrap();
        assert!(p[0].abs() < 1.0 && (p[1] + 180.0).abs() < 1e-9 && (p[2] + 360.0).abs() < 1.0, "{p:?}");
        // −1/(s+1) は 180° から
        let (_, p) = response(&tf(&[-1.0], &[1.0, 1.0], None), &[1e-3]).unwrap();
        assert!((p[0] - 180.0).abs() < 1.0, "{p:?}");
        // 離散時間の積分器 1/(z−1) は −90° から
        let (_, p) = response(&tf(&[1.0], &[1.0, -1.0], Some(0.1)), &[1e-3]).unwrap();
        assert!((p[0] + 90.0).abs() < 1.0, "{p:?}");
    }

    #[test]
    fn chebyshev_basis() {
        // T_2 = 2x² − 1、U_2 = 4x² − 1
        assert_eq!(chebyshev(&[0.0, 0.0, 1.0], false), [2.0, 0.0, -1.0]);
        assert_eq!(chebyshev(&[0.0, 0.0, 1.0], true), [4.0, 0.0, -1.0]);
    }

    #[test]
    fn classic_margins() {
        // 1/(s(s+1)(s+2)): 位相交差は √2 rad/s、ゲイン余裕は 6
        let m = margins(&tf(&[1.0], &[1.0, 3.0, 2.0, 0.0], None)).unwrap();
        assert_eq!(m.gain.len(), 1);
        assert!((m.gain[0].0 - 6.0).abs() < 1e-9 && (m.gain[0].1 - 2f64.sqrt()).abs() < 1e-9, "{m:?}");
        assert!(m.stable);
    }
}
