// 時間応答（ステップ・インパルス・ランプ・任意の入力）と、ステップ応答の特性値。
//
// 連続時間: 入力のラプラス変換を掛けた G(s)/s^k（インパルス k = 0、ステップ k = 1、ランプ k = 2）のインパルス応答
// y(t) = C e^{At} B を、状態空間（可制御正準形）で求める。遷移行列 e^{Ah} を区間の長さごとに一度だけ求めて
// x(t + h) = e^{Ah} x(t) と進めるので、数値積分の誤差は入らない。任意の入力（lsim）は、サンプルの間を直線でつなぎ
// （一次ホールド）、区間ごとに厳密に解く。
// 離散時間: 状態空間の差分方程式 x[k+1] = A x[k] + B u[k]、y[k] = C x[k] + D u[k] をそのまま進める。

use std::collections::HashMap;
use std::f64::consts::PI;

use crate::control::{Tf, tf2ss};
use crate::error::{Result, bail};
use crate::linalg;
use crate::value::{Array, C64};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Impulse,
    Step,
    Ramp,
}

impl Input {
    fn order(self) -> usize {
        match self {
            Input::Impulse => 0,
            Input::Step => 1,
            Input::Ramp => 2,
        }
    }
}

// 状態空間（行列は行優先）
struct Dense {
    n: usize,
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
    d: f64,
}

fn dense(num: &[f64], den: &[f64]) -> Result<Dense> {
    let ss = tf2ss(num, den)?;
    let n = ss.a.rows;
    let a = (0..n * n).map(|k| ss.a.get(k / n, k % n)).collect();
    Ok(Dense { n, a, b: ss.b.data, c: ss.c.data, d: ss.d })
}

fn mat_vec(m: &[f64], x: &[f64]) -> Vec<f64> {
    let n = x.len();
    (0..m.len() / n.max(1)).map(|i| (0..n).map(|j| m[i * n + j] * x[j]).sum()).collect()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// e^{M}（M は行優先の size×size）を行優先で
fn expm(m: &[f64], size: usize) -> Result<Vec<f64>> {
    let e = linalg::expm(&Array::num(size, size, (0..size * size).map(|k| m[(k % size) * size + k / size]).collect()))?;
    Ok((0..size * size).map(|k| e.get(k / size, k % size)).collect())
}

fn check_proper(g: &Tf) -> Result<()> {
    if g.relative_degree() < 0 {
        bail!("分子の次数が分母より高い（プロパーでない）伝達関数の時間応答は求められません。", "Cannot compute the time response of an improper transfer function (numerator degree higher than the denominator).");
    }
    Ok(())
}

/// 時刻を確かめる（0 以上で増える順）
pub fn check_times(t: &[f64]) -> Result<()> {
    if t.iter().any(|x| !x.is_finite() || *x < 0.0) {
        bail!("時刻は 0 以上の有限の数にしてください。", "Times must be finite and nonnegative.");
    }
    if t.windows(2).any(|w| w[1] <= w[0]) {
        bail!("時刻は増える順に並べてください。", "Times must be in increasing order.");
    }
    Ok(())
}

/// 連続時間の系の、時刻 t（0 以上で増える順）での応答。インパルス応答の直達項 D·δ(t) は含めない（MATLAB と同じ）
pub fn continuous(g: &Tf, input: Input, t: &[f64]) -> Result<Vec<f64>> {
    check_proper(g)?;
    check_times(t)?;
    let mut den = g.den.clone();
    den.extend(std::iter::repeat_n(0.0, input.order()));
    let ss = dense(&g.num, &den)?;
    if ss.n == 0 {
        return Ok(vec![0.0; t.len()]);
    }
    // 区間の長さごとの遷移行列（等間隔なら 1 つで済む。計算の誤差だけ違う長さは同じとみなす）
    let mut cache: HashMap<String, Vec<f64>> = HashMap::new();
    let mut x = ss.b.clone();
    let mut now = 0.0;
    let mut y = Vec::with_capacity(t.len());
    for &ti in t {
        let h = ti - now;
        if h > 0.0 {
            let key = format!("{h:.12e}");
            if !cache.contains_key(&key) {
                let scaled: Vec<f64> = ss.a.iter().map(|v| v * h).collect();
                cache.insert(key.clone(), expm(&scaled, ss.n)?);
            }
            x = mat_vec(&cache[&key], &x);
            now = ti;
        }
        y.push(dot(&ss.c, &x));
    }
    Ok(y)
}

/// 離散時間の系に入力の列 u を入れた応答（最初は静止している）
pub fn discrete_input(g: &Tf, u: &[f64]) -> Result<Vec<f64>> {
    discrete_input_checked(g, u, &|| Ok(()))
}

/// discrete_input と同じ。1 サンプルごとに check を呼び、エラーなら途中でやめる（停止ボタン）
pub fn discrete_input_checked(g: &Tf, u: &[f64], check: &dyn Fn() -> Result<()>) -> Result<Vec<f64>> {
    check_proper(g)?;
    let ss = dense(&g.num, &g.den)?;
    let mut x = vec![0.0; ss.n];
    let mut y = Vec::with_capacity(u.len());
    for &uk in u {
        check()?;
        y.push(dot(&ss.c, &x) + ss.d * uk);
        let ax = mat_vec(&ss.a, &x);
        x = ax.iter().zip(&ss.b).map(|(v, b)| v + b * uk).collect();
    }
    Ok(y)
}

/// 離散時間の系の、steps 個のサンプルでの応答。インパルスは面積 1 のパルス（u[0] = 1/Ts。MATLAB と同じ）
pub fn discrete(g: &Tf, input: Input, steps: usize) -> Result<Vec<f64>> {
    let ts = g.ts.expect("離散時間の系");
    let u: Vec<f64> = (0..steps)
        .map(|k| match input {
            Input::Impulse => {
                if k == 0 {
                    1.0 / ts
                } else {
                    0.0
                }
            }
            Input::Step => 1.0,
            Input::Ramp => k as f64 * ts,
        })
        .collect();
    discrete_input(g, &u)
}

// 一次ホールドの 1 区間: x(t + h) = Φ x(t) + Γ0 u(t) + Γ1 v（v は入力の傾き）
type Hold = (Vec<f64>, Vec<f64>, Vec<f64>);

/// 連続時間の系に、時刻 t の入力 u（サンプルの間は直線でつなぐ）を入れた応答（最初は静止している）
pub fn simulate(g: &Tf, t: &[f64], u: &[f64]) -> Result<Vec<f64>> {
    simulate_checked(g, t, u, &|| Ok(()))
}

/// simulate と同じ。1 区間ごとに check を呼び、エラーなら途中でやめる（停止ボタン）
pub fn simulate_checked(g: &Tf, t: &[f64], u: &[f64], check: &dyn Fn() -> Result<()>) -> Result<Vec<f64>> {
    check_proper(g)?;
    check_times(t)?;
    if t.len() != u.len() {
        bail!("時刻と入力の数が合いません（{} と {}）。", "The numbers of times and inputs differ ({} and {}).", t.len(), u.len());
    }
    let ss = dense(&g.num, &g.den)?;
    let n = ss.n;
    if n == 0 {
        return Ok(u.iter().map(|v| ss.d * v).collect());
    }
    // M = [[A, B, 0], [0, 0, 1], [0, 0, 0]]·h の e^M の上の n 行に、Φ = e^{Ah}、Γ0 = ∫ e^{A(h−τ)} B dτ、
    // Γ1 = ∫ e^{A(h−τ)} B τ dτ が現れる（入力 u(τ) = u_k + v τ を状態に加えた形）
    let mut cache: HashMap<String, Hold> = HashMap::new();
    let mut x = vec![0.0; n];
    let mut y = Vec::with_capacity(u.len());
    if let Some(&u0) = u.first() {
        y.push(ss.d * u0);
    }
    for k in 0..t.len().saturating_sub(1) {
        check()?;
        let h = t[k + 1] - t[k];
        let key = format!("{h:.12e}");
        if !cache.contains_key(&key) {
            let size = n + 2;
            let mut m = vec![0.0; size * size];
            for i in 0..n {
                for j in 0..n {
                    m[i * size + j] = ss.a[i * n + j] * h;
                }
                m[i * size + n] = ss.b[i] * h;
            }
            m[n * size + n + 1] = h;
            let e = expm(&m, size)?;
            let phi = (0..n * n).map(|q| e[(q / n) * size + q % n]).collect();
            let gamma0 = (0..n).map(|i| e[i * size + n]).collect();
            let gamma1 = (0..n).map(|i| e[i * size + n + 1]).collect();
            cache.insert(key.clone(), (phi, gamma0, gamma1));
        }
        let (phi, gamma0, gamma1) = &cache[&key];
        let slope = (u[k + 1] - u[k]) / h;
        let px = mat_vec(phi, &x);
        x = (0..n).map(|i| px[i] + gamma0[i] * u[k] + gamma1[i] * slope).collect();
        y.push(dot(&ss.c, &x) + ss.d * u[k + 1]);
    }
    Ok(y)
}

// ==== 時間の範囲 ====

// 極を連続時間の s に写したもの（離散時間は log(z)/Ts。z = 0 は除く）
fn s_poles(g: &Tf) -> Result<Vec<C64>> {
    Ok(g.poles()?
        .into_iter()
        .filter_map(|p| match g.ts {
            Some(t) => (p.norm() > 0.0).then(|| p.ln() / t),
            None => Some(p),
        })
        .collect())
}

// 見やすい切りのよい数に切り上げる
fn nice_ceil(x: f64) -> f64 {
    let base = 10f64.powf(x.log10().floor());
    [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0].into_iter().map(|m| m * base).find(|v| *v >= x * (1.0 - 1e-12)).unwrap_or(10.0 * base)
}

/// 指定がないときの終わりの時刻。安定なら最も遅い極の時定数の 6 倍、不安定なら増え方が見える長さ
pub fn auto_final_time(systems: &[&Tf]) -> Result<f64> {
    let mut stable_rate = f64::INFINITY;
    let mut unstable_rate: f64 = 0.0;
    let mut oscillation: f64 = 0.0;
    for g in systems {
        for p in s_poles(g)? {
            let scale = p.norm().max(1e-12);
            if p.re < -1e-9 * scale {
                stable_rate = stable_rate.min(-p.re);
            } else if p.re > 1e-9 * scale {
                unstable_rate = unstable_rate.max(p.re);
            } else if p.im.abs() > 0.0 {
                oscillation = oscillation.max(10.0 * PI / p.im.abs());
            }
        }
    }
    let mut t = if unstable_rate > 0.0 {
        5.0 / unstable_rate
    } else {
        let settle = if stable_rate.is_finite() { 6.0 / stable_rate } else { 0.0 };
        let t = settle.max(oscillation);
        if t > 0.0 { t } else { 10.0 }
    };
    // 離散時間は少なくとも 20 サンプル
    for g in systems {
        if let Some(ts) = g.ts {
            t = t.max(20.0 * ts);
        }
    }
    Ok(nice_ceil(t))
}

/// 連続時間の系を描く点の数（最も速い極の周期・時定数あたり 40 点。1000〜20000 点）
pub fn points_for(systems: &[&Tf], final_time: f64) -> Result<usize> {
    let mut fastest: f64 = 0.0;
    for g in systems.iter().filter(|g| !g.is_discrete()) {
        for p in s_poles(g)? {
            fastest = fastest.max(p.norm());
        }
    }
    Ok(((final_time * fastest * 40.0 / (2.0 * PI)).ceil() as usize).clamp(1000, 20000))
}

/// 0 から final_time まで、等間隔の count 点
pub fn linspace(final_time: f64, count: usize) -> Vec<f64> {
    (0..count).map(|i| final_time * i as f64 / (count - 1) as f64).collect()
}

/// 離散時間の系のサンプルの時刻（0, Ts, …, final_time まで）
pub fn sample_times(ts: f64, final_time: f64) -> Vec<f64> {
    let steps = (final_time / ts + 1e-9).floor() as usize;
    (0..=steps).map(|k| k as f64 * ts).collect()
}

// ==== ステップ応答の特性値 ====

/// stepinfo の結果（MATLAB と同じフィールド）。求められないものは NaN
#[derive(Debug, Clone, PartialEq)]
pub struct StepInfo {
    pub rise_time: f64,
    pub transient_time: f64,
    pub settling_time: f64,
    pub settling_min: f64,
    pub settling_max: f64,
    pub overshoot: f64,
    pub undershoot: f64,
    pub peak: f64,
    pub peak_time: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct InfoOptions {
    // 整定の範囲（定常値に対する割合。既定 2%）
    pub settling_threshold: f64,
    // 立ち上がり時間の範囲（既定 10% → 90%）
    pub rise_limits: (f64, f64),
}

impl Default for InfoOptions {
    fn default() -> Self {
        Self { settling_threshold: 0.02, rise_limits: (0.1, 0.9) }
    }
}

impl StepInfo {
    fn unknown() -> Self {
        let nan = f64::NAN;
        Self {
            rise_time: nan,
            transient_time: nan,
            settling_time: nan,
            settling_min: nan,
            settling_max: nan,
            overshoot: nan,
            undershoot: nan,
            peak: nan,
            peak_time: nan,
        }
    }
}

// v が level を最初に越える（下から上へ）時刻。連続なら隣の点の間を直線で補間する
fn first_crossing(t: &[f64], v: &[f64], level: f64, interpolate: bool) -> f64 {
    if v.first().is_some_and(|&x| x >= level) {
        return t[0];
    }
    for i in 1..v.len() {
        if v[i - 1] < level && v[i] >= level {
            return if interpolate { t[i - 1] + (level - v[i - 1]) / (v[i] - v[i - 1]) * (t[i] - t[i - 1]) } else { t[i] };
        }
    }
    f64::NAN
}

// |e| ≤ band に入ったまま出なくなる時刻（計算した範囲で収まっていなければ NaN）
fn settle(t: &[f64], e: &[f64], band: f64, interpolate: bool) -> f64 {
    let Some(last) = e.iter().rposition(|x| x.abs() > band) else { return t[0] };
    if last + 1 >= e.len() {
        return f64::NAN;
    }
    if !interpolate {
        return t[last + 1];
    }
    let (a, b) = (e[last].abs(), e[last + 1].abs());
    t[last] + (a - band) / (a - b) * (t[last + 1] - t[last])
}

/// 応答のデータ（時刻 t、値 y、定常値 yfinal、初期値 0）から特性値を求める。interpolate は連続時間のデータか
pub fn info_from_data(t: &[f64], y: &[f64], yfinal: f64, options: InfoOptions, interpolate: bool) -> StepInfo {
    analyze(t, y, yfinal, options, interpolate).0
}

// 特性値と、立ち上がりの始めと終わりの時刻
fn analyze(t: &[f64], y: &[f64], yfinal: f64, options: InfoOptions, interpolate: bool) -> (StepInfo, f64, f64) {
    let mut info = StepInfo::unknown();
    if y.is_empty() || !yfinal.is_finite() {
        return (info, f64::NAN, f64::NAN);
    }
    // 最大の |y| と、その時刻（連続なら前後の点を通る放物線の頂点として、点の間隔より細かく）
    let peak = (0..y.len()).max_by(|&i, &j| y[i].abs().partial_cmp(&y[j].abs()).unwrap_or(std::cmp::Ordering::Equal)).expect("空でない");
    let (mut peak_time, mut peak_value) = (t[peak], y[peak].abs());
    if interpolate && peak > 0 && peak + 1 < y.len() {
        let (a, b, c) = (y[peak - 1].abs(), y[peak].abs(), y[peak + 1].abs());
        let curvature = a - 2.0 * b + c;
        if curvature < 0.0 {
            let shift = 0.5 * (a - c) / curvature;
            peak_time += shift * (t[peak + 1] - t[peak]);
            peak_value = b - 0.25 * (a - c) * shift;
        }
    }
    info.peak = peak_value;
    info.peak_time = peak_time;
    if yfinal == 0.0 {
        return (info, f64::NAN, f64::NAN);
    }
    // 定常値を 1 とした値
    let v: Vec<f64> = y.iter().map(|x| x / yfinal).collect();
    let (low, high) = options.rise_limits;
    let t_low = first_crossing(t, &v, low, interpolate);
    let t_high = first_crossing(t, &v, high, interpolate);
    info.rise_time = t_high - t_low;
    let error: Vec<f64> = y.iter().map(|x| x - yfinal).collect();
    info.settling_time = settle(t, &error, options.settling_threshold * yfinal.abs(), interpolate);
    let largest_error = error.iter().fold(0.0_f64, |m, e| m.max(e.abs()));
    info.transient_time = settle(t, &error, options.settling_threshold * largest_error, interpolate);
    if t_high.is_finite() {
        // 立ち上がった後（定常値の 90% に達した後）の最小値と最大値。連続なら、補間で求めた 90% の点も含める
        let mut after: Vec<f64> = t.iter().zip(&v).filter(|(ti, _)| **ti >= t_high).map(|(_, vi)| *vi).collect();
        if interpolate {
            after.push(high);
        }
        let (low_v, high_v) = after.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
        let (p, q) = (low_v * yfinal, high_v * yfinal);
        (info.settling_min, info.settling_max) = (p.min(q), p.max(q));
    }
    // 行き過ぎ量は、放物線で求めた最大値を使う（最大の |y| が定常値と同じ向きのとき）
    let v_max = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let v_peak = if y[peak] * yfinal > 0.0 { v_max.max(peak_value / yfinal.abs()) } else { v_max };
    info.overshoot = 100.0 * (v_peak - 1.0).max(0.0);
    info.undershoot = 100.0 * (-v.iter().copied().fold(f64::INFINITY, f64::min)).max(0.0);
    (info, t_low, t_high)
}

// 格子で見つけた時刻 center のまわり（±dt）を 200 等分して計算し直し、f(y) が 0 になる時刻を求める
// （last なら最後に 0 になる時刻）。遷移行列での計算は厳密なので、補間の誤差だけが小さくなる
fn refine(g: &Tf, center: f64, dt: f64, f: impl Fn(f64) -> f64, last: bool) -> Result<f64> {
    let window: Vec<f64> = (0..=200).map(|k| center - dt + 2.0 * dt * k as f64 / 200.0).filter(|x| *x >= 0.0).collect();
    if window.len() < 2 {
        return Ok(center);
    }
    let v: Vec<f64> = continuous(g, Input::Step, &window)?.into_iter().map(f).collect();
    let mut found = None;
    for i in 1..v.len() {
        if (v[i - 1] < 0.0) != (v[i] < 0.0) {
            found = Some(window[i - 1] + v[i - 1] / (v[i - 1] - v[i]) * (window[i] - window[i - 1]));
            if !last {
                break;
            }
        }
    }
    Ok(found.unwrap_or(center))
}

// 特性値を求めるための長さ（最も遅い極の時定数の 25 倍）と点の数（最も速い極の周期あたり 200 点。20000〜200000 点）
const SETTLE_FACTOR: f64 = 25.0;

/// 系のステップ応答の特性値。安定でなければすべて NaN
pub fn step_info(g: &Tf, options: InfoOptions) -> Result<StepInfo> {
    Ok(step_infos(g, &[options])?.remove(0))
}

/// いくつかの条件（整定の範囲など）での特性値。ステップ応答は 1 回だけ計算する
pub fn step_infos(g: &Tf, options: &[InfoOptions]) -> Result<Vec<StepInfo>> {
    check_proper(g)?;
    if !g.is_stable()? {
        return Ok(options.iter().map(|_| StepInfo::unknown()).collect());
    }
    let yfinal = g.dc_gain();
    let poles = s_poles(g)?;
    let slowest = poles.iter().map(|p| -p.re).fold(f64::INFINITY, f64::min);
    let fastest = poles.iter().map(|p| p.norm()).fold(0.0, f64::max);
    let horizon = if slowest.is_finite() && slowest > 0.0 { SETTLE_FACTOR / slowest } else { 1.0 };
    if let Some(ts) = g.ts {
        let t = sample_times(ts, horizon.max(50.0 * ts));
        let y = discrete(g, Input::Step, t.len())?;
        return Ok(options.iter().map(|&o| info_from_data(&t, &y, yfinal, o, false)).collect());
    }
    let points = ((horizon * fastest * 200.0 / (2.0 * PI)).ceil() as usize).clamp(20_000, 200_000);
    let t = linspace(horizon, points + 1);
    let y = continuous(g, Input::Step, &t)?;
    let dt = t[1] - t[0];
    let largest_error = y.iter().fold(0.0_f64, |m, v| m.max((v - yfinal).abs()));
    // 最大値の時刻は条件によらないので、狭い区間で計算し直すのは 1 回だけ（最大の |y| が定常値と同じ向きかも覚える）
    let mut peak_cache: Option<(StepInfo, bool)> = None;
    options
        .iter()
        .map(|&options| {
            let (mut info, t_low, t_high) = analyze(&t, &y, yfinal, options, true);
            let (low, high) = options.rise_limits;
            if info.rise_time.is_finite() {
                let a = refine(g, t_low, dt, |y| y / yfinal - low, false)?;
                let b = refine(g, t_high, dt, |y| y / yfinal - high, false)?;
                info.rise_time = b - a;
            }
            let band = options.settling_threshold * yfinal.abs();
            if info.settling_time > 0.0 {
                info.settling_time = refine(g, info.settling_time, dt, |y| (y - yfinal).abs() - band, true)?;
            }
            if info.transient_time > 0.0 {
                let band = options.settling_threshold * largest_error;
                info.transient_time = refine(g, info.transient_time, dt, |y| (y - yfinal).abs() - band, true)?;
            }
            // 最大値: 狭い区間で計算し直して、放物線の頂点を求め直す
            if info.peak_time > dt && info.peak_time + dt < horizon {
                let (fine, same_sign) = match &peak_cache {
                    Some(cached) => cached.clone(),
                    None => {
                        let window: Vec<f64> = (0..=200).map(|k| info.peak_time - dt + 2.0 * dt * k as f64 / 200.0).collect();
                        let yw = continuous(g, Input::Step, &window)?;
                        let cached = (info_from_data(&window, &yw, yfinal, options, true), yw[100] * yfinal > 0.0);
                        peak_cache = Some(cached.clone());
                        cached
                    }
                };
                info.peak = fine.peak;
                info.peak_time = fine.peak_time;
                if same_sign && info.overshoot > 0.0 {
                    info.overshoot = 100.0 * (fine.peak / yfinal.abs() - 1.0).max(0.0);
                    if yfinal > 0.0 {
                        info.settling_max = info.settling_max.max(fine.peak);
                    } else {
                        info.settling_min = info.settling_min.min(-fine.peak);
                    }
                }
            }
            Ok(info)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tf(num: &[f64], den: &[f64], ts: Option<f64>) -> Tf {
        Tf::new(num.to_vec(), den.to_vec(), ts).unwrap()
    }

    #[test]
    fn first_order() {
        // 1/(s+1) のステップ応答は 1 − e^{−t}、インパルス応答は e^{−t}、ランプ応答は t − 1 + e^{−t}
        let g = tf(&[1.0], &[1.0, 1.0], None);
        let t = [0.0, 0.5, 1.0, 3.0];
        let step = continuous(&g, Input::Step, &t).unwrap();
        let impulse = continuous(&g, Input::Impulse, &t).unwrap();
        let ramp = continuous(&g, Input::Ramp, &t).unwrap();
        for (k, &ti) in t.iter().enumerate() {
            assert!((step[k] - (1.0 - (-ti).exp())).abs() < 1e-14);
            assert!((impulse[k] - (-ti).exp()).abs() < 1e-14);
            assert!((ramp[k] - (ti - 1.0 + (-ti).exp())).abs() < 1e-14);
        }
        // 一次ホールドの lsim: ランプ入力は厳密
        let tt: Vec<f64> = (0..=30).map(|k| k as f64 * 0.1).collect();
        let y = simulate(&g, &tt, &tt).unwrap();
        assert!((y[30] - (3.0 - 1.0 + (-3.0f64).exp())).abs() < 1e-13);
    }

    #[test]
    fn discrete_steps() {
        // 0.5/(z − 0.5): y[k] = 1 − 0.5^k
        let g = tf(&[0.5], &[1.0, -0.5], Some(0.1));
        let y = discrete(&g, Input::Step, 4).unwrap();
        assert_eq!(y, [0.0, 0.5, 0.75, 0.875]);
        // インパルスは u[0] = 1/Ts
        let y = discrete(&g, Input::Impulse, 3).unwrap();
        assert_eq!(y, [0.0, 5.0, 2.5]);
    }

    #[test]
    fn nice_times() {
        assert_eq!(nice_ceil(6.0), 6.0);
        assert_eq!(nice_ceil(7.0), 8.0);
        assert_eq!(nice_ceil(0.031), 0.04);
    }
}
