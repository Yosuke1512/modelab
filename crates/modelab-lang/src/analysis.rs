// ブロック線図の応答パネル（画面）のための計算。伝達関数の係数を受け取り、ボード線図・ナイキスト線図・時間応答と特性値・
// 任意の入力への応答を、フェーズ 2 の関数（freq・time）で求める。結果は画面にそのまま渡せる形（JSON）にする。

use serde::{Deserialize, Serialize};

use crate::control::Tf;
use crate::error::{Result, bail};
use crate::freq::{self, BODE_POINTS_PER_DECADE, NYQUIST_POINTS_PER_DECADE};
use crate::time::{self, InfoOptions, Input};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BodeData {
    pub w: Vec<f64>,
    // 求められない点（極の上など）は NaN（JSON では null）
    pub magnitude_db: Vec<f64>,
    pub phase_deg: Vec<f64>,
}

fn check_range(wmin: f64, wmax: f64) -> Result<()> {
    if !(wmin > 0.0 && wmax > wmin && wmax.is_finite()) {
        bail!("角周波数の範囲は 0 < 下限 < 上限 にしてください。", "The frequency range must satisfy 0 < lower < upper.");
    }
    Ok(())
}

/// ボード線図（離散時間の系は π/Ts まで）
pub fn bode(g: &Tf, wmin: f64, wmax: f64) -> Result<BodeData> {
    check_range(wmin, wmax)?;
    let w = freq::grid(g, (wmin, wmax), BODE_POINTS_PER_DECADE);
    let (values, phase) = freq::response(g, &w)?;
    let magnitude_db = values
        .iter()
        .map(|v| {
            let db = 20.0 * v.norm().log10();
            if db.is_finite() { db } else { f64::NAN }
        })
        .collect();
    Ok(BodeData { w, magnitude_db, phase_deg: phase })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NyquistData {
    pub w: Vec<f64>,
    pub re: Vec<f64>,
    pub im: Vec<f64>,
    // 表示範囲 [xmin, xmax, ymin, ymax]（-1 と原点を含め、無限遠へ伸びる部分を切る）
    pub extent: [f64; 4],
}

/// ナイキスト線図（ω > 0 の部分。ω < 0 の部分は画面で共役にして描く）
pub fn nyquist(g: &Tf, wmin: f64, wmax: f64) -> Result<NyquistData> {
    check_range(wmin, wmax)?;
    let w = freq::grid(g, (wmin, wmax), NYQUIST_POINTS_PER_DECADE);
    let values: Vec<_> = w.iter().map(|&x| g.freq(x)).collect();
    let finite = |x: f64| if x.is_finite() { x } else { f64::NAN };
    let extent = freq::nyquist_extent(std::slice::from_ref(&values));
    Ok(NyquistData { re: values.iter().map(|v| finite(v.re)).collect(), im: values.iter().map(|v| finite(v.im)).collect(), w, extent })
}

/// 時間応答の種類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResponseKind {
    Step,
    Ramp,
    Impulse,
}

/// ステップ応答の特性値（loop-canvas と同じ項目）。求められないものは None
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepCharacteristics {
    pub final_value: f64,
    // 遅れ時間（定常値の 50% に達するまで）
    pub delay_time: Option<f64>,
    // 立ち上がり時間（10% → 90%）
    pub rise_time: Option<f64>,
    // 行き過ぎ時間（行き過ぎがなければ None）
    pub peak_time: Option<f64>,
    pub overshoot_percent: f64,
    // 整定時間（±2%、±5%）
    pub settling_time2: Option<f64>,
    pub settling_time5: Option<f64>,
}

/// 安定かどうかと極、ステップ応答の特性値（安定なときだけ）、ランプ入力の定常偏差（連続時間で安定なときだけ。追従できなければ Inf）
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    // [実部, 虚部]
    pub poles: Vec<[f64; 2]>,
    pub stable: bool,
    pub step: Option<StepCharacteristics>,
    pub ramp_error: Option<f64>,
}

fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

pub fn analyze(g: &Tf) -> Result<Analysis> {
    let poles = g.poles()?.into_iter().map(|p| [p.re, p.im]).collect();
    let stable = g.is_stable()?;
    if !stable {
        return Ok(Analysis { poles, stable, step: None, ramp_error: None });
    }
    // 既定（立ち上がり 10% → 90%、整定 ±2%）、整定 ±5%、遅れ時間（0 → 50% を立ち上がりとして測る）
    let infos = time::step_infos(
        g,
        &[
            InfoOptions::default(),
            InfoOptions { settling_threshold: 0.05, ..InfoOptions::default() },
            InfoOptions { rise_limits: (0.0, 0.5), ..InfoOptions::default() },
        ],
    )?;
    let (info, info5, delay) = (&infos[0], &infos[1], &infos[2]);
    let step = StepCharacteristics {
        final_value: g.dc_gain(),
        delay_time: finite(delay.rise_time),
        rise_time: finite(info.rise_time),
        peak_time: (info.overshoot > 1e-6).then_some(info.peak_time).and_then(finite),
        overshoot_percent: if info.overshoot.is_finite() { info.overshoot } else { 0.0 },
        settling_time2: finite(info.settling_time),
        settling_time5: finite(info5.settling_time),
    };
    // ランプ入力の定常偏差 lim (r − y) = lim_{s→0} (1 − T(s))/s。T(0) ≠ 1 なら偏差は増え続ける
    let ramp_error = (!g.is_discrete()).then(|| {
        let at = |p: &[f64], k: usize| if p.len() > k { p[p.len() - 1 - k] } else { 0.0 };
        let (n0, n1, d0, d1) = (at(&g.num, 0), at(&g.num, 1), at(&g.den, 0), at(&g.den, 1));
        if (d0 - n0).abs() > 1e-9 * d0.abs().max(1.0) { f64::INFINITY } else { (d1 - n1) / d0 }
    });
    Ok(Analysis { poles, stable, step: Some(step), ramp_error })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimeData {
    pub t: Vec<f64>,
    pub y: Vec<f64>,
    // 入力（ステップ・ランプ。インパルスは描かない）
    pub input: Option<Vec<f64>>,
    // 離散時間の系（サンプルの値）
    pub discrete: bool,
    pub analysis: Analysis,
}

/// 0 から t_end までの時間応答と、特性値
pub fn time_response(g: &Tf, kind: ResponseKind, t_end: f64) -> Result<TimeData> {
    if !(t_end > 0.0 && t_end.is_finite()) {
        bail!("時間の範囲には正の数を入れてください。", "The time range must be a positive number.");
    }
    let input = match kind {
        ResponseKind::Step => Input::Step,
        ResponseKind::Ramp => Input::Ramp,
        ResponseKind::Impulse => Input::Impulse,
    };
    let (t, y) = match g.ts {
        None => {
            let t = time::linspace(t_end, time::points_for(&[g], t_end)?);
            let y = time::continuous(g, input, &t)?;
            (t, y)
        }
        Some(ts) => {
            let t = time::sample_times(ts, t_end);
            let y = time::discrete(g, input, t.len())?;
            (t, y)
        }
    };
    let input_values = match kind {
        ResponseKind::Step => Some(vec![1.0; t.len()]),
        ResponseKind::Ramp => Some(t.clone()),
        ResponseKind::Impulse => None,
    };
    Ok(TimeData { input: input_values, y, discrete: g.is_discrete(), analysis: analyze(g)?, t })
}

/// 時刻 t の入力 u への応答（連続時間はサンプルの間を直線でつなぐ。離散時間は u をサンプルの列として使う）
pub fn simulate(g: &Tf, t: &[f64], u: &[f64]) -> Result<Vec<f64>> {
    match g.ts {
        None => time::simulate(g, t, u),
        Some(_) => {
            if t.len() != u.len() {
                bail!("時刻と入力の数が合いません（{} と {}）。", "The numbers of times and inputs differ ({} and {}).", t.len(), u.len());
            }
            time::discrete_input(g, u)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characteristics() {
        // 1/(s^2+s+1): 行き過ぎ量 16.3%、ランプ入力の定常偏差は 1（T(0) = 1、(d1 − n1)/d0 = 1）
        let g = Tf::new(vec![1.0], vec![1.0, 1.0, 1.0], None).unwrap();
        let a = analyze(&g).unwrap();
        let step = a.step.unwrap();
        assert!((step.overshoot_percent - 16.30335348215808).abs() < 1e-6 && step.peak_time.is_some());
        assert!((a.ramp_error.unwrap() - 1.0).abs() < 1e-12 && a.stable);
        // 1/(s+1): 行き過ぎなし、定常値 1
        let a = analyze(&Tf::new(vec![1.0], vec![1.0, 1.0], None).unwrap()).unwrap();
        let step = a.step.unwrap();
        assert!(step.peak_time.is_none() && (step.delay_time.unwrap() - 2f64.ln()).abs() < 1e-9);
        // 不安定なら特性値なし
        let a = analyze(&Tf::new(vec![1.0], vec![1.0, -1.0], None).unwrap()).unwrap();
        assert!(!a.stable && a.step.is_none());
        let d = time_response(&Tf::new(vec![1.0], vec![1.0, 1.0], None).unwrap(), ResponseKind::Ramp, 5.0).unwrap();
        assert_eq!(d.input.unwrap().last(), d.t.last());
    }
}
