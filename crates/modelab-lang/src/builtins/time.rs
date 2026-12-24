// 時間応答の組み込み関数（step、impulse、ramp、lsim、stepinfo）と、極と零点の図（pzmap）。
// 線図の関数は、戻り値を受けなければ図を描き、受ければ値を返す（MATLAB と同じ）。ramp は独自の関数。

use std::sync::Arc;

use super::freq::{System, column, prepare_axes, single, systems};
use super::{Builtin, is_text, none, text};
use crate::error::{Result, bail};
use crate::display::fmt_g;
use crate::figure::{COLOR_ORDER, FigureEvent, LineStyle, Mark, Series, SeriesKind};
use crate::interp::Interp;
use crate::time::{self, InfoOptions, Input, StepInfo};
use crate::value::{Array, C64, Record, Value};
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("step", step),
    ("impulse", impulse),
    ("ramp", ramp),
    ("lsim", lsim),
    ("stepinfo", stepinfo),
    ("pzmap", pzmap),
];

struct Curve {
    t: Vec<f64>,
    y: Vec<f64>,
    style: LineStyle,
    discrete: bool,
    // 特性値の点（ステップ応答で、安定なときだけ）: (x, y, 説明)
    marks: Vec<(f64, f64, String)>,
}

// 描いた線の上の、時刻 x での値（隣の点の間を直線でつなぐ）
fn value_at(t: &[f64], y: &[f64], x: f64) -> f64 {
    match t.iter().position(|&ti| ti >= x) {
        Some(0) => y[0],
        Some(i) => y[i - 1] + (y[i] - y[i - 1]) * (x - t[i - 1]) / (t[i] - t[i - 1]),
        None => *y.last().unwrap_or(&f64::NAN),
    }
}

// ステップ応答の特性値の点（最大値・立ち上がり（90% の点）・整定時間・定常値）。描いた範囲の外の点は出さない
fn step_marks(g: &crate::control::Tf, t: &[f64], y: &[f64]) -> Result<Vec<(f64, f64, String)>> {
    let info = time::step_info(g, InfoOptions::default())?;
    let yfinal = g.dc_gain();
    if !yfinal.is_finite() || yfinal == 0.0 || !info.peak.is_finite() {
        return Ok(Vec::new());
    }
    let end = t.last().copied().unwrap_or(0.0);
    let n = |x: f64| fmt_g(x, 4);
    let mut marks = Vec::new();
    if info.overshoot > 1e-6 && info.peak_time <= end {
        let peak = value_at(t, y, info.peak_time).signum() * info.peak;
        marks.push((info.peak_time, peak, tr!("最大値 {}（t = {} s）、行き過ぎ量 {}%", "Peak {} (t = {} s), overshoot {}%", n(peak), n(info.peak_time), n(info.overshoot))));
    }
    if info.rise_time.is_finite()
        && let Some(i) = (1..y.len()).find(|&i| y[i] / yfinal >= 0.9)
    {
        let (a, b) = (y[i - 1] / yfinal, y[i] / yfinal);
        let t90 = if b > a { t[i - 1] + (0.9 - a) / (b - a) * (t[i] - t[i - 1]) } else { t[i] };
        marks.push((t90, 0.9 * yfinal, tr!("立ち上がり時間 {} s（10% → 90%）", "Rise time {} s (10% → 90%)", n(info.rise_time))));
    }
    if info.settling_time.is_finite() && info.settling_time <= end {
        marks.push((info.settling_time, value_at(t, y, info.settling_time), tr!("整定時間 {} s（±2%）", "Settling time {} s (±2%)", n(info.settling_time))));
    }
    marks.push((end, yfinal, tr!("定常値 {}", "Final value {}", n(yfinal))));
    Ok(marks)
}

// 最後の数値の引数: スカラーなら終わりの時刻、ベクトルなら時刻の列
fn time_curves(name: &str, systems: &[System], extra: &Option<Vec<f64>>, input: Input) -> Result<Vec<Curve>> {
    let tfs: Vec<&crate::control::Tf> = systems.iter().map(|s| &s.tf).collect();
    let (final_time, times) = match extra.as_deref() {
        None => (time::auto_final_time(&tfs)?, None),
        Some([t]) => {
            if !(*t > 0.0 && t.is_finite()) {
                bail!("{name} の終わりの時刻は正の数にしてください。", "The final time in {name} must be positive.");
            }
            (*t, None)
        }
        Some(t) => {
            time::check_times(t)?;
            (*t.last().expect("空でない"), Some(t.to_vec()))
        }
    };
    let count = time::points_for(&tfs, final_time)?;
    systems
        .iter()
        .map(|s| {
            let g = &s.tf;
            let (t, y) = match g.ts {
                None => {
                    let t = times.clone().unwrap_or_else(|| time::linspace(final_time, count));
                    let y = time::continuous(g, input, &t)?;
                    (t, y)
                }
                Some(ts) => {
                    let t = time::sample_times(ts, final_time);
                    let y = time::discrete(g, input, t.len())?;
                    (t, y)
                }
            };
            let marks = if input == Input::Step { step_marks(g, &t, &y)? } else { Vec::new() };
            Ok(Curve { t, y, style: s.style.clone(), discrete: g.is_discrete(), marks })
        })
        .collect()
}

fn guide() -> LineStyle {
    LineStyle { color: Some("k".into()), line: Some(":".into()), marker: None }
}

// 時間応答の図を描く。hold on なら線を足す。guide は入力の線（ランプ入力や lsim の入力）
fn draw_time(interp: &mut Interp, curves: Vec<Curve>, title: &str, guide_line: Option<(Vec<f64>, Vec<f64>)>) {
    let figure = interp.figures.current();
    let keep = prepare_axes(figure);
    let axes = figure.current_axes_mut();
    if !keep {
        axes.title = title.into();
        axes.xlabel = pick("時間 (s)", "Time (seconds)").into();
        axes.ylabel = pick("振幅", "Amplitude").into();
        axes.grid = true;
    }
    for c in curves {
        let kind = if c.discrete { SeriesKind::Stairs } else { SeriesKind::Line };
        let series = axes.series.len();
        axes.marks.extend(c.marks.into_iter().map(|(x, y, label)| Mark { x, y, label, series }));
        axes.series.push(Series { x: c.t, y: c.y, style: c.style, kind, label: None });
    }
    if let Some((x, y)) = guide_line {
        axes.series.push(Series { x, y, style: guide(), kind: SeriesKind::Line, label: None });
    }
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
}

fn response(interp: &mut Interp, name: &str, args: Vec<Value>, nargout: usize, input: Input, title: &str) -> Result<Vec<Value>> {
    let (systems, extra) = systems(name, &args)?;
    if nargout > 0 {
        single(name, &systems)?;
    }
    let curves = time_curves(name, &systems, &extra, input)?;
    if nargout > 0 {
        let c = curves.into_iter().next().expect("系は 1 つ");
        return Ok(vec![column(c.y).into(), column(c.t).into()]);
    }
    // ランプ応答には、入力 r(t) = t を点線で重ねる
    let guide_line = (input == Input::Ramp).then(|| {
        let end = curves.iter().filter_map(|c| c.t.last().copied()).fold(0.0, f64::max);
        (vec![0.0, end], vec![0.0, end])
    });
    draw_time(interp, curves, title, guide_line);
    none()
}

// step(G)、step(G1, 'r', G2)、step(G, Tfinal)、step(G, t)、[y, t] = step(G)
fn step(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    response(interp, "step", args, nargout, Input::Step, pick("ステップ応答", "Step Response"))
}

// インパルス応答。連続時間の直達項 D·δ(t) は含めない。離散時間は面積 1 のパルス（u[0] = 1/Ts）への応答（MATLAB と同じ）
fn impulse(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    response(interp, "impulse", args, nargout, Input::Impulse, pick("インパルス応答", "Impulse Response"))
}

// ランプ応答（入力 r(t) = t）
fn ramp(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    response(interp, "ramp", args, nargout, Input::Ramp, pick("ランプ応答", "Ramp Response"))
}

fn real_vector(value: &Value, what: &str) -> Result<Vec<f64>> {
    let a = value.array()?;
    if is_text(value) || a.is_complex() || !(a.is_vector() || a.is_scalar()) {
        bail!("{what}は実数のベクトルにしてください。", "Expected a real vector for {what}.");
    }
    Ok(a.data.clone())
}

// lsim(G, u, t)、lsim(G1, G2, u, t)、[y, t] = lsim(G, u, t)。連続時間はサンプルの間の入力を直線でつなぐ
fn lsim(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    if args.len() < 3 {
        bail!("lsim は lsim(G, u, t) の形で使ってください（u は入力、t は時刻）。", "Use lsim as lsim(G, u, t) (u is the input, t the time).");
    }
    let (head, tail) = args.split_at(args.len() - 2);
    let (systems, extra) = systems("lsim", head)?;
    if extra.is_some() {
        bail!("lsim は lsim(G, u, t) の形で使ってください（u は入力、t は時刻）。", "Use lsim as lsim(G, u, t) (u is the input, t the time).");
    }
    let u = real_vector(&tail[0], pick("lsim の入力 u ", "the input u in lsim"))?;
    let t = real_vector(&tail[1], pick("lsim の時刻 t ", "the time t in lsim"))?;
    if u.len() != t.len() {
        bail!("lsim の入力と時刻の数が合いません（{} と {}）。", "The numbers of inputs and times in lsim differ ({} and {}).", u.len(), t.len());
    }
    time::check_times(&t)?;
    let curves: Vec<Curve> = systems
        .iter()
        .map(|s| {
            let y = match s.tf.ts {
                None => time::simulate(&s.tf, &t, &u)?,
                Some(ts) => {
                    // 離散時間は、u をサンプルの列として使う（t は Ts おきのはず）
                    if t.windows(2).any(|w| ((w[1] - w[0]) - ts).abs() > 1e-6 * ts) {
                        bail!("離散時間の系の lsim では、時刻 t をサンプル時間 {ts} おきにしてください。", "For a discrete-time system, the times t in lsim must be spaced by the sample time {ts}.");
                    }
                    time::discrete_input(&s.tf, &u)?
                }
            };
            Ok(Curve { t: t.clone(), y, style: s.style.clone(), discrete: s.tf.is_discrete(), marks: Vec::new() })
        })
        .collect::<Result<_>>()?;
    if nargout > 0 {
        single("lsim", &systems)?;
        let c = curves.into_iter().next().expect("系は 1 つ");
        return Ok(vec![column(c.y).into(), column(c.t).into()]);
    }
    draw_time(interp, curves, pick("線形シミュレーション", "Linear Simulation Results"), Some((t, u)));
    none()
}

fn info_record(info: StepInfo) -> Value {
    let s = |x: f64| Value::from(Array::scalar(x));
    Value::Record(Arc::new(Record::new(vec![
        ("RiseTime", s(info.rise_time)),
        ("TransientTime", s(info.transient_time)),
        ("SettlingTime", s(info.settling_time)),
        ("SettlingMin", s(info.settling_min)),
        ("SettlingMax", s(info.settling_max)),
        ("Overshoot", s(info.overshoot)),
        ("Undershoot", s(info.undershoot)),
        ("Peak", s(info.peak)),
        ("PeakTime", s(info.peak_time)),
    ])))
}

// 'SettlingTimeThreshold', 0.05 と 'RiseTimeLimits', [0.05 0.95]
fn info_options(args: &[Value]) -> Result<InfoOptions> {
    let mut options = InfoOptions::default();
    if !args.len().is_multiple_of(2) {
        bail!("stepinfo のオプションは、名前と値の組にしてください。", "Options of stepinfo must be name-value pairs.");
    }
    for pair in args.chunks(2) {
        let name = text(&pair[0], pick("stepinfo のオプションの名前", "the option name in stepinfo"))?;
        let value = real_vector(&pair[1], &tr!("stepinfo の {name} ", "{name} in stepinfo"))?;
        match (name.to_lowercase().as_str(), value.as_slice()) {
            ("settlingtimethreshold", [x]) if *x > 0.0 && *x < 1.0 => options.settling_threshold = *x,
            ("risetimelimits", [a, b]) if 0.0 <= *a && a < b && *b <= 1.0 => options.rise_limits = (*a, *b),
            ("settlingtimethreshold", _) => bail!("SettlingTimeThreshold は 0 と 1 の間の数にしてください（既定 0.02）。", "SettlingTimeThreshold must be between 0 and 1 (default 0.02)."),
            ("risetimelimits", _) => bail!("RiseTimeLimits は [下限 上限]（0〜1）にしてください（既定 [0.1 0.9]）。", "RiseTimeLimits must be [lower upper] between 0 and 1 (default [0.1 0.9])."),
            _ => bail!("stepinfo のオプション「{name}」は使えません（SettlingTimeThreshold、RiseTimeLimits）。", "Unknown option '{name}' for stepinfo (SettlingTimeThreshold, RiseTimeLimits)."),
        }
    }
    Ok(options)
}

// stepinfo(G)、stepinfo(y, t)、stepinfo(y, t, yfinal)。どれも後ろにオプションを付けられる
fn stepinfo(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    if args.is_empty() {
        bail!("stepinfo には伝達関数か、応答のデータ（y, t）を渡してください。", "stepinfo needs a transfer function or response data (y, t).");
    }
    if let Value::Tf(g) = &args[0] {
        let options = info_options(&args[1..])?;
        return Ok(vec![info_record(time::step_info(g, options)?)]);
    }
    let numeric = args.iter().take_while(|a| !is_text(a)).count();
    if !(2..=3).contains(&numeric) {
        bail!("stepinfo(y, t) か stepinfo(y, t, yfinal) の形で使ってください。", "Use stepinfo(y, t) or stepinfo(y, t, yfinal).");
    }
    let y = real_vector(&args[0], pick("stepinfo の y ", "y in stepinfo"))?;
    let t = real_vector(&args[1], pick("stepinfo の t ", "t in stepinfo"))?;
    if y.len() != t.len() || y.is_empty() {
        bail!("stepinfo の y と t の数が合いません（{} と {}）。", "The numbers of y and t in stepinfo differ ({} and {}).", y.len(), t.len());
    }
    let yfinal = match args.get(2).filter(|_| numeric == 3) {
        Some(v) => *real_vector(v, pick("stepinfo の yfinal ", "yfinal in stepinfo"))?.first().unwrap_or(&f64::NAN),
        None => *y.last().expect("空でない"),
    };
    let options = info_options(&args[numeric..])?;
    Ok(vec![info_record(time::info_from_data(&t, &y, yfinal, options, true))])
}

fn complex_column(values: Vec<C64>) -> Array {
    let n = values.len();
    Array::from_complex(n, 1, values)
}

// pzmap(G)、pzmap(G1, G2)、[p, z] = pzmap(G)。極は ×、零点は ○。離散時間の系があれば単位円を描く
fn pzmap(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    let (systems, extra) = systems("pzmap", &args)?;
    if extra.is_some() {
        bail!("pzmap には伝達関数（と線の書式）だけを渡してください。", "pzmap takes only transfer functions (and line styles).");
    }
    if nargout > 0 {
        let g = single("pzmap", &systems)?;
        return Ok(vec![complex_column(g.poles()?).into(), complex_column(g.zeros()?).into()]);
    }
    let figure = interp.figures.current();
    let keep = prepare_axes(figure);
    let axes = figure.current_axes_mut();
    if !keep {
        axes.title = pick("極と零点", "Pole-Zero Map").into();
        axes.xlabel = pick("実軸", "Real Axis").into();
        axes.ylabel = pick("虚軸", "Imaginary Axis").into();
        axes.grid = true;
        axes.equal = true;
    }
    let mut points: Vec<C64> = vec![C64::new(0.0, 0.0)];
    let first = axes.series.len();
    for (i, s) in systems.iter().enumerate() {
        // 系ごとに色をそろえる（極と零点で同じ色）
        let color = s.style.color.clone().unwrap_or_else(|| COLOR_ORDER[(first / 2 + i) % COLOR_ORDER.len()].to_string());
        let poles = s.tf.poles()?;
        let zeros = s.tf.zeros()?;
        points.extend(&poles);
        points.extend(&zeros);
        for (values, marker) in [(poles, "x"), (zeros, "o")] {
            if values.is_empty() {
                continue;
            }
            let style = LineStyle { color: Some(color.clone()), line: None, marker: Some(marker.into()) };
            axes.series.push(Series {
                x: values.iter().map(|v| v.re).collect(),
                y: values.iter().map(|v| v.im).collect(),
                style,
                kind: SeriesKind::Line,
                label: None,
            });
        }
    }
    if systems.iter().any(|s| s.tf.is_discrete()) {
        let circle: Vec<C64> = (0..=200).map(|k| C64::from_polar(1.0, 2.0 * std::f64::consts::PI * k as f64 / 200.0)).collect();
        points.extend([C64::new(-1.0, -1.0), C64::new(1.0, 1.0)]);
        axes.series.push(Series {
            x: circle.iter().map(|v| v.re).collect(),
            y: circle.iter().map(|v| v.im).collect(),
            style: guide(),
            kind: SeriesKind::Line,
            label: None,
        });
    }
    // 表示範囲: すべての点と原点を含め、縦と横の幅をそろえる
    let (x0, x1) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.re), b.max(p.re)));
    let (y0, y1) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.im), b.max(p.im)));
    let half = 0.55 * (x1 - x0).max(y1 - y0).max(1e-3);
    let (xc, yc) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let merge = |old: Option<[f64; 2]>, new: [f64; 2]| match (keep, old) {
        (true, Some(o)) => [o[0].min(new[0]), o[1].max(new[1])],
        _ => new,
    };
    axes.xlim = Some(merge(axes.xlim, [xc - half, xc + half]));
    axes.ylim = Some(merge(axes.ylim, [yc - half, yc + half]));
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    none()
}
