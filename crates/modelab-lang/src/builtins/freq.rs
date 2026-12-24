// 周波数応答の組み込み関数（freqresp、evalfr、bode、nyquist、margin、allmargin、bandwidth）。
// 線図の関数は、戻り値を受けなければ図を描き、受ければ値を返す（MATLAB と同じ）。
// MATLAB は 1×1×N の配列を返すが、3 次元の配列はないので N×1 の列で返す。

use std::sync::Arc;

use super::{Builtin, arity, is_text, none, one, text};
use crate::control::Tf;
use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::figure::{Axes, Figure, FigureEvent, LineStyle, Scale, Series, SeriesKind, parse_style};
use crate::freq::{self, BODE_POINTS_PER_DECADE, NYQUIST_POINTS_PER_DECADE};
use crate::interp::Interp;
use crate::value::{Array, C64, Record, Value};
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("freqresp", freqresp),
    ("evalfr", evalfr),
    ("bode", bode),
    ("nyquist", nyquist),
    ("margin", margin),
    ("allmargin", allmargin),
    ("bandwidth", bandwidth),
];

/// 描く系と線の書式
pub(crate) struct System {
    pub tf: Tf,
    pub style: LineStyle,
}

/// 引数を、系（それぞれの後ろに線の書式を付けてよい）の並びと、最後の数値（周波数や時間）に分ける
pub(crate) fn systems(name: &str, args: &[Value]) -> Result<(Vec<System>, Option<Vec<f64>>)> {
    let mut out = Vec::new();
    let mut extra = None;
    let mut i = 0;
    while i < args.len() {
        match &args[i] {
            Value::Tf(tf) => {
                let style = match args.get(i + 1) {
                    Some(s) if is_text(s) => {
                        i += 1;
                        parse_style(&text(s, pick("線の書式", "the line style"))?)?
                    }
                    _ => LineStyle::default(),
                };
                out.push(System { tf: (**tf).clone(), style });
            }
            Value::Array(a) if i == args.len() - 1 && !out.is_empty() && !is_text(&args[i]) => {
                if a.is_complex() || !(a.is_vector() || a.is_scalar()) {
                    bail!("{name} の最後の引数は実数のベクトルにしてください（{}）。", "The last argument of {name} must be a real vector ({}).", a.size_text());
                }
                extra = Some(a.data.clone());
            }
            other if is_text(other) => bail!("{name} の {} 番目の引数「{}」は、伝達関数の後ろに置いてください。", "Put argument {} ('{}') of {name} after a transfer function.", i + 1, text(other, "")?),
            other => bail!("{name} の {} 番目の引数は伝達関数にしてください（{} が渡されました）。", "Argument {} of {name} must be a transfer function (got {}).", i + 1, other.class_name()),
        }
        i += 1;
    }
    if out.is_empty() {
        bail!("{name} には伝達関数を渡してください。", "{name} needs a transfer function.");
    }
    Ok((out, extra))
}

/// 値を返すときは、系を 1 つだけにする
pub(crate) fn single<'a>(name: &str, systems: &'a [System]) -> Result<&'a Tf> {
    if systems.len() != 1 {
        bail!("{name} で値を受け取るときは、伝達関数を 1 つだけ渡してください。", "To get values from {name}, give only one transfer function.");
    }
    Ok(&systems[0].tf)
}

pub(crate) fn column(values: Vec<f64>) -> Array {
    let n = values.len();
    Array::num(n, 1, values)
}

fn complex_column(values: Vec<C64>) -> Array {
    let n = values.len();
    Array::from_complex(n, 1, values)
}

fn db(v: C64) -> f64 {
    let x = 20.0 * v.norm().log10();
    if x.is_finite() { x } else { f64::NAN }
}

fn row(values: Vec<f64>) -> Value {
    let n = values.len();
    Array::num(1, n, values).into()
}

// H = freqresp(G, w)、[H, w] = freqresp(G)
fn freqresp(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("freqresp", &args, 1, 2)?;
    let (systems, w) = systems("freqresp", &args)?;
    let g = single("freqresp", &systems)?;
    let w = match w {
        Some(w) => w,
        None => freq::grid(g, freq::auto_range(&[g])?, BODE_POINTS_PER_DECADE),
    };
    freq::check_frequencies(&w)?;
    let values = w.iter().map(|&x| g.freq(x)).collect();
    Ok(vec![complex_column(values).into(), column(w).into()])
}

// evalfr(G, x): x（複素数でよい）での値
fn evalfr(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("evalfr", &args, 2, 2)?;
    let Value::Tf(g) = &args[0] else { bail!("evalfr の 1 番目の引数は伝達関数にしてください。", "The 1st argument of evalfr must be a transfer function.") };
    let x = args[1].array()?;
    one(Array::from_complex(x.rows, x.cols, x.complex_values().into_iter().map(|z| g.eval(z))))
}

// ボード線図の縦軸の名前（[日本語, 英語]。描いたあとに言語を切り替えても、ボード線図の図だと分かるように両方を見る）
const MAGNITUDE_LABEL: [&str; 2] = ["ゲイン (dB)", "Magnitude (dB)"];
const PHASE_LABEL: [&str; 2] = ["位相 (deg)", "Phase (deg)"];

/// 1 つの軸に描く図（ナイキスト線図・時間応答・極と零点）の軸を用意する。今の軸に描き（subplot の中でもよい）、
/// hold off なら軸を描き直す。ボード線図の図（2×1）の上に描くときは、図全体を描き直す。戻り値は、hold on で線を足すか
pub(crate) fn prepare_axes(figure: &mut Figure) -> bool {
    let bode = figure.rows == 2
        && figure.cols == 1
        && figure.axes.len() == 2
        && MAGNITUDE_LABEL.contains(&figure.axes[0].ylabel.as_str())
        && PHASE_LABEL.contains(&figure.axes[1].ylabel.as_str());
    let keep = figure.current_axes().hold;
    if !keep {
        if bode {
            figure.clear();
        } else {
            figure.current_axes_mut().reset();
        }
    }
    keep
}

struct BodeCurve {
    w: Vec<f64>,
    values: Vec<C64>,
    phase: Vec<f64>,
    style: LineStyle,
}

fn bode_curves(systems: &[System], w: &Option<Vec<f64>>) -> Result<Vec<BodeCurve>> {
    let range = freq::auto_range(&systems.iter().map(|s| &s.tf).collect::<Vec<_>>())?;
    systems
        .iter()
        .map(|s| {
            let w = w.clone().unwrap_or_else(|| freq::grid(&s.tf, range, BODE_POINTS_PER_DECADE));
            let (values, phase) = freq::response(&s.tf, &w)?;
            Ok(BodeCurve { w, values, phase, style: s.style.clone() })
        })
        .collect()
}

fn line(x: Vec<f64>, y: Vec<f64>, style: LineStyle) -> Series {
    Series { x, y, style, kind: SeriesKind::Line, label: None }
}

// 補助の線（安定余裕の目安）
fn guide() -> LineStyle {
    LineStyle { color: Some("k".into()), line: Some(":".into()), marker: None }
}

/// 安定余裕の印: ゲイン余裕は位相交差の周波数に、位相余裕はゲイン交差の周波数に縦の線を引く
struct MarginMarks {
    gain: Option<(f64, f64)>,
    phase: Option<(f64, f64)>,
}

// ボード線図を描く。hold on で 2×1 の図があれば線を足し、なければ図を描き直す
fn draw_bode(interp: &mut Interp, curves: Vec<BodeCurve>, title: String, marks: Option<(&Tf, MarginMarks)>) -> Result<()> {
    let figure = interp.figures.current();
    let keep = figure.rows == 2 && figure.cols == 1 && figure.axes.len() == 2 && figure.current_axes().hold;
    if !keep {
        figure.clear();
    }
    let span = curves.iter().filter_map(|c| Some([*c.w.iter().find(|x| **x > 0.0)?, *c.w.last()?])).fold(
        [f64::INFINITY, 0.0],
        |acc, [a, b]| [acc[0].min(a), acc[1].max(b)],
    );
    for position in [1, 2] {
        figure.subplot(2, 1, position)?;
        let axes: &mut Axes = figure.current_axes_mut();
        if !keep {
            axes.xscale = Scale::Log;
            axes.grid = true;
            // ゲインと位相の横軸の拡大・移動を連動させる。位相の目盛りは 45° などの倍数
            axes.xlink = Some(1);
            axes.ytick_degrees = position == 2;
            if position == 1 {
                axes.title = title.clone();
                axes.ylabel = pick(MAGNITUDE_LABEL[0], MAGNITUDE_LABEL[1]).into();
            } else {
                axes.ylabel = pick(PHASE_LABEL[0], PHASE_LABEL[1]).into();
                axes.xlabel = pick("周波数 (rad/s)", "Frequency (rad/s)").into();
            }
        }
        for c in &curves {
            let y = if position == 1 { c.values.iter().map(|&v| db(v)).collect() } else { c.phase.clone() };
            axes.series.push(line(c.w.clone(), y, c.style.clone()));
        }
        let Some((g, marks)) = &marks else { continue };
        if span[0] >= span[1] {
            continue;
        }
        if position == 1 {
            axes.series.push(line(span.to_vec(), vec![0.0, 0.0], guide()));
            if let Some((gm, w)) = marks.gain.filter(|(_, w)| *w > 0.0) {
                axes.series.push(line(vec![w, w], vec![-20.0 * gm.log10(), 0.0], guide()));
            }
        } else if let Some((pm, w)) = marks.phase.filter(|(_, w)| *w > 0.0) {
            let (_, phase) = freq::response(g, &[w])?;
            let level = phase[0] - pm;
            axes.series.push(line(span.to_vec(), vec![level, level], guide()));
            axes.series.push(line(vec![w, w], vec![level, phase[0]], guide()));
        }
    }
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    Ok(())
}

// bode(G)、bode(G1, 'r', G2, 'b--')、bode(G, w)、[mag, phase, w] = bode(G)（mag は比、phase は度）
fn bode(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    let (systems, w) = systems("bode", &args)?;
    if nargout > 0 {
        single("bode", &systems)?;
        let curve = bode_curves(&systems, &w)?.remove(0);
        return Ok(vec![column(curve.values.iter().map(|v| v.norm()).collect()).into(), column(curve.phase).into(), column(curve.w).into()]);
    }
    let curves = bode_curves(&systems, &w)?;
    draw_bode(interp, curves, pick("ボード線図", "Bode Diagram").into(), None)?;
    none()
}

// nyquist(G)、nyquist(G1, G2, w)、[re, im, w] = nyquist(G)
fn nyquist(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    let (systems, w) = systems("nyquist", &args)?;
    let range = freq::auto_range(&systems.iter().map(|s| &s.tf).collect::<Vec<_>>())?;
    let curves: Vec<(Vec<f64>, Vec<C64>)> = systems
        .iter()
        .map(|s| {
            let w = w.clone().unwrap_or_else(|| freq::grid(&s.tf, range, NYQUIST_POINTS_PER_DECADE));
            freq::check_frequencies(&w)?;
            let values = w.iter().map(|&x| s.tf.freq(x)).collect();
            Ok((w, values))
        })
        .collect::<Result<_>>()?;
    let finite = |x: f64| if x.is_finite() { x } else { f64::NAN };
    if nargout > 0 {
        single("nyquist", &systems)?;
        let (w, values) = curves.into_iter().next().expect("系は 1 つ");
        let re = values.iter().map(|v| finite(v.re)).collect();
        let im = values.iter().map(|v| finite(v.im)).collect();
        return Ok(vec![column(re).into(), column(im).into(), column(w).into()]);
    }
    let extent = freq::nyquist_extent(&curves.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>());
    let figure = interp.figures.current();
    let keep = prepare_axes(figure);
    let axes = figure.current_axes_mut();
    if !keep {
        axes.title = pick("ナイキスト線図", "Nyquist Diagram").into();
        axes.xlabel = pick("実軸", "Real Axis").into();
        axes.ylabel = pick("虚軸", "Imaginary Axis").into();
        axes.grid = true;
        axes.equal = true;
    }
    for ((_, values), s) in curves.iter().zip(&systems) {
        // ω < 0（共役）を ω が −∞ から 0 へ、切れ目（NaN）を挟んで ω > 0 を 0 から ∞ へ
        let mut x: Vec<f64> = values.iter().rev().map(|v| finite(v.re)).collect();
        let mut y: Vec<f64> = values.iter().rev().map(|v| finite(-v.im)).collect();
        x.push(f64::NAN);
        y.push(f64::NAN);
        x.extend(values.iter().map(|v| finite(v.re)));
        y.extend(values.iter().map(|v| finite(v.im)));
        axes.series.push(line(x, y, s.style.clone()));
    }
    let critical = LineStyle { color: Some("r".into()), line: None, marker: Some("+".into()) };
    if !axes.series.iter().any(|s| s.style == critical) {
        axes.series.push(line(vec![-1.0], vec![0.0], critical));
    }
    let (xlim, ylim) = ([extent[0], extent[1]], [extent[2], extent[3]]);
    let merge = |old: Option<[f64; 2]>, new: [f64; 2]| match (keep, old) {
        (true, Some(o)) => [o[0].min(new[0]), o[1].max(new[1])],
        _ => new,
    };
    axes.xlim = Some(merge(axes.xlim, xlim));
    axes.ylim = Some(merge(axes.ylim, ylim));
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    none()
}

fn margin_text(gm: (f64, f64), pm: (f64, f64)) -> String {
    let gain = if gm.0.is_finite() {
        tr!("Gm = {} dB（{} rad/s）", "Gm = {} dB (at {} rad/s)", fmt_g(20.0 * gm.0.log10(), 3), fmt_g(gm.1, 3))
    } else {
        "Gm = Inf".into()
    };
    let phase = if pm.0.is_finite() { tr!("Pm = {}°（{} rad/s）", "Pm = {}° (at {} rad/s)", fmt_g(pm.0, 3), fmt_g(pm.1, 3)) } else { "Pm = Inf".into() };
    tr!("{gain}、{phase}", "{gain}, {phase}")
}

// [Gm, Pm, Wcg, Wcp] = margin(G)（Gm は比、Pm は度）。戻り値を受けなければ、余裕を書き込んだボード線図を描く
fn margin(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    let (systems, w) = systems("margin", &args)?;
    let g = single("margin", &systems)?.clone();
    let m = freq::margins(&g)?;
    let gm = freq::smallest(&m.gain, |x| x.ln().abs());
    let pm = freq::smallest(&m.phase, f64::abs);
    if nargout > 0 {
        return Ok([gm.0, pm.0, gm.1, pm.1].into_iter().map(|x| Array::scalar(x).into()).collect());
    }
    let curves = bode_curves(&systems, &w)?;
    let marks = MarginMarks { gain: gm.0.is_finite().then_some(gm), phase: pm.0.is_finite().then_some(pm) };
    draw_bode(interp, curves, margin_text(gm, pm), Some((&g, marks)))?;
    none()
}

// allmargin(G): すべての安定余裕を構造体で
fn allmargin(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("allmargin", &args, 1, 1)?;
    let (systems, _) = systems("allmargin", &args)?;
    let m = freq::margins(single("allmargin", &systems)?)?;
    let firsts = |v: &[(f64, f64)]| row(v.iter().map(|p| p.0).collect());
    let seconds = |v: &[(f64, f64)]| row(v.iter().map(|p| p.1).collect());
    one(Value::Record(Arc::new(Record::new(vec![
        ("GainMargin", firsts(&m.gain)),
        ("GMFrequency", seconds(&m.gain)),
        ("PhaseMargin", firsts(&m.phase)),
        ("PMFrequency", seconds(&m.phase)),
        ("DelayMargin", firsts(&m.delay)),
        ("DMFrequency", seconds(&m.delay)),
        ("Stable", Array::logical(m.stable).into()),
    ]))))
}

// bandwidth(G)、bandwidth(G, dbdrop)（既定は −3 dB）
fn bandwidth(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("bandwidth", &args, 1, 2)?;
    let (systems, drop) = systems("bandwidth", &args)?;
    let g = single("bandwidth", &systems)?;
    let drop = match drop.as_deref() {
        None => -3.0,
        Some([d]) if *d < 0.0 => *d,
        _ => bail!("bandwidth の dbdrop は負のスカラーにしてください（既定は -3）。", "dbdrop in bandwidth must be a negative scalar (default -3)."),
    };
    one(Array::scalar(freq::bandwidth(g, drop)?))
}
