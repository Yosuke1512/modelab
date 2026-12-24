// 伝達関数の組み込み関数（作る・取り出す、結合、解析、部分分数展開、状態空間との変換、離散化）。

use super::{Builtin, arity, array, is_text, none, number, one, text};
use crate::control::{StateSpace, Tf, ss2tf as to_tf, tf2ss as to_ss};
use crate::diagram;
use crate::discretize::{self, Method};
use crate::display::exp_text;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::polynomial as poly;
use crate::value::{Array, C64, Value};
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("tf", tf),
    ("zpk", zpk),
    ("tfdata", tfdata),
    ("isdt", isdt),
    ("isct", isct),
    ("feedback", feedback),
    ("series", series),
    ("parallel", parallel),
    ("minreal", minreal),
    ("pole", pole),
    ("zero", zero),
    ("dcgain", dcgain),
    ("isstable", isstable),
    ("damp", damp),
    ("residue", residue),
    ("tf2ss", tf2ss),
    ("ss2tf", ss2tf),
    ("c2d", c2d),
    ("d2c", d2c),
    ("diagtf", diagtf),
    ("sim", sim),
];

/// 伝達関数の引数（スカラーの数値は定数のゲイン）
pub(crate) fn tf_arg(value: &Value, what: &str) -> Result<Tf> {
    match value {
        Value::Tf(tf) => Ok((**tf).clone()),
        Value::Array(a) if a.is_scalar() && !a.is_complex() => Ok(Tf::gain(a.data[0], None)),
        other => bail!("{what}には伝達関数を渡してください（{} が渡されました）。", "Expected a transfer function for {what} (got {}).", other.class_name()),
    }
}

fn coefficients(value: &Value, what: &str) -> Result<Vec<f64>> {
    let a = value.array()?;
    if a.is_complex() {
        bail!("{what}の係数は実数にしてください。", "The coefficients of {what} must be real.");
    }
    if !a.is_vector() && !a.is_empty() {
        bail!("{what}の係数はベクトルにしてください（{}）。", "The coefficients of {what} must be a vector ({}).", a.size_text());
    }
    Ok(a.data.clone())
}

fn sample_time(value: Option<&Value>) -> Result<Option<f64>> {
    match value {
        None => Ok(None),
        Some(v) => {
            let t = number(v.array()?, pick("サンプル時間", "the sample time"))?;
            // tf(num, den, 0) は連続時間（MATLAB と同じ）
            Ok(if t == 0.0 { None } else { Some(t) })
        }
    }
}

fn column(values: Vec<C64>) -> Array {
    let n = values.len();
    Array::from_complex(n, 1, values)
}

// tf(num, den)、tf(num, den, Ts)、tf('s')、tf('z', Ts)、tf(k)、tf(G)
fn tf(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("tf", &args, 1, 3)?;
    if is_text(&args[0]) {
        return match text(&args[0], "")?.as_str() {
            "s" => one(Tf::new(vec![1.0, 0.0], vec![1.0], None)?),
            "z" => {
                let Some(ts) = sample_time(args.get(1))? else {
                    bail!("tf('z', Ts) のように、サンプル時間を指定してください。", "Give the sample time, as in tf('z', Ts).");
                };
                one(Tf::new(vec![1.0, 0.0], vec![1.0], Some(ts))?)
            }
            other => bail!("tf('{other}') は使えません（'s' か 'z'）。", "tf('{other}') is not supported (use 's' or 'z')."),
        };
    }
    if args.len() == 1 {
        return one(tf_arg(&args[0], "tf")?);
    }
    let num = coefficients(&args[0], pick("分子", "the numerator"))?;
    let den = coefficients(&args[1], pick("分母", "the denominator"))?;
    one(Tf::new(num, den, sample_time(args.get(2))?)?)
}

// 根から実数の係数の多項式を作る（根が共役の組でなければエラー）
fn real_polynomial(roots: &[C64], what: &str) -> Result<Vec<f64>> {
    if !poly::conjugate_pairs(roots) {
        bail!("{what}が共役の組になっていないので、実数の係数の伝達関数にできません。", "The {what} do not form conjugate pairs, so there is no transfer function with real coefficients.");
    }
    Ok(poly::real_from_roots(roots))
}

// zpk(z, p, k)、zpk(z, p, k, Ts)。伝達関数（tf）を返す
fn zpk(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("zpk", &args, 3, 4)?;
    let zeros = array(&args, 0)?.complex_values();
    let poles = array(&args, 1)?.complex_values();
    let k = number(array(&args, 2)?, pick("zpk のゲイン", "the gain in zpk"))?;
    let num = poly::scale(&real_polynomial(&zeros, pick("零点", "zeros"))?, k);
    one(Tf::new(num, real_polynomial(&poles, pick("極", "poles"))?, sample_time(args.get(3))?)?)
}

// [num, den, Ts] = tfdata(G)（'v' は付けても付けなくても、行ベクトルで返す）
fn tfdata(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("tfdata", &args, 1, 2)?;
    let g = tf_arg(&args[0], "tfdata")?;
    Ok(vec![Array::row(g.num.clone()).into(), Array::row(g.den.clone()).into(), Array::scalar(g.ts.unwrap_or(0.0)).into()])
}

fn isdt(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("isdt", &args, 1, 1)?;
    one(Array::logical(tf_arg(&args[0], "isdt")?.is_discrete()))
}

fn isct(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("isct", &args, 1, 1)?;
    one(Array::logical(!tf_arg(&args[0], "isct")?.is_discrete()))
}

// 2 つの系のサンプル時間をそろえる（定数のゲインは相手に合わせる）
fn pair(a: &Value, b: &Value, name: &str) -> Result<(Tf, Tf)> {
    let (mut x, mut y) = (tf_arg(a, name)?, tf_arg(b, name)?);
    if !matches!(a, Value::Tf(_)) {
        x.ts = y.ts;
    }
    if !matches!(b, Value::Tf(_)) {
        y.ts = x.ts;
    }
    Ok((x, y))
}

// feedback(G, H)（負帰還）、feedback(G, H, +1)（正帰還）
fn feedback(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("feedback", &args, 2, 3)?;
    let (g, h) = pair(&args[0], &args[1], "feedback")?;
    let sign = match args.get(2) {
        Some(s) => {
            let v = number(s.array()?, pick("feedback の符号", "the sign in feedback"))?;
            if v != 1.0 && v != -1.0 {
                bail!("feedback の符号は +1（正帰還）か -1（負帰還）にしてください。", "The sign in feedback must be +1 (positive feedback) or -1 (negative feedback).");
            }
            v
        }
        None => -1.0,
    };
    one(g.feedback(&h, sign)?)
}

// series(G1, G2) = G2·G1
fn series(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("series", &args, 2, 2)?;
    let (g1, g2) = pair(&args[0], &args[1], "series")?;
    one(g2.mul(&g1)?)
}

// parallel(G1, G2) = G1 + G2
fn parallel(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("parallel", &args, 2, 2)?;
    let (g1, g2) = pair(&args[0], &args[1], "parallel")?;
    one(g1.add(&g2)?)
}

fn minreal(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("minreal", &args, 1, 2)?;
    let g = tf_arg(&args[0], "minreal")?;
    let tol = match args.get(1) {
        Some(t) => Some(number(t.array()?, pick("minreal の許容誤差", "the tolerance in minreal"))?),
        None => None,
    };
    one(g.minreal(tol)?)
}

fn pole(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("pole", &args, 1, 1)?;
    one(column(tf_arg(&args[0], "pole")?.poles()?))
}

// [z, k] = zero(G)
fn zero(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("zero", &args, 1, 1)?;
    let g = tf_arg(&args[0], "zero")?;
    let k = if poly::is_zero(&g.num) { 0.0 } else { g.num[0] / g.den[0] };
    Ok(vec![column(g.zeros()?).into(), Array::scalar(k).into()])
}

fn dcgain(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("dcgain", &args, 1, 1)?;
    one(Array::scalar(tf_arg(&args[0], "dcgain")?.dc_gain()))
}

fn isstable(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("isstable", &args, 1, 1)?;
    one(Array::logical(tf_arg(&args[0], "isstable")?.is_stable()?))
}

/// 極ごとの固有角周波数・減衰比（離散時間の極は s = log(z)/Ts に写してから求める）。固有角周波数の小さい順
pub(crate) fn damping(g: &Tf) -> Result<Vec<(C64, f64, f64)>> {
    let mut rows: Vec<(C64, f64, f64)> = g
        .poles()?
        .into_iter()
        .map(|p| {
            let s = match g.ts {
                Some(t) => p.ln() / t,
                None => p,
            };
            let wn = s.norm();
            let zeta = if wn == 0.0 { -1.0 } else { -s.re / wn };
            (p, wn, zeta)
        })
        .collect();
    rows.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    Ok(rows)
}

// damp(G): 表を出す。[wn, zeta, p] = damp(G)
fn damp(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("damp", &args, 1, 1)?;
    let g = tf_arg(&args[0], "damp")?;
    let rows = damping(&g)?;
    if nargout > 0 {
        let n = rows.len();
        return Ok(vec![
            Array::num(n, 1, rows.iter().map(|r| r.1).collect()).into(),
            Array::num(n, 1, rows.iter().map(|r| r.2).collect()).into(),
            column(rows.iter().map(|r| r.0).collect()).into(),
        ]);
    }
    // 列の幅（全角の文字は 2 つ分に数えて、右をそろえる）
    const WIDTHS: [usize; 4] = [24, 12, 16, 12];
    let line = |cells: [&str; 4]| -> String {
        cells.iter().zip(WIDTHS).map(|(c, w)| " ".repeat(w.saturating_sub(display_width(c))) + c).collect::<String>() + "\n"
    };
    let e = |x: f64| exp_text(x, 2);
    let mut s = line([pick("極", "Pole"), pick("減衰比", "Damping"), pick("固有角周波数", "Frequency"), pick("時定数", "Time Constant")]);
    s.push_str(&line(["", "", "(rad/s)", "(s)"]));
    s.push('\n');
    for (p, wn, zeta) in rows {
        let pole = if p.im == 0.0 { e(p.re) } else { format!("{} {} {}i", e(p.re), if p.im < 0.0 { '-' } else { '+' }, e(p.im.abs())) };
        let tau = if zeta * wn > 0.0 { e(1.0 / (zeta * wn)) } else { "-".into() };
        s.push_str(&line([&pole, &e(zeta), &e(wn), &tau]));
    }
    s.push('\n');
    interp.print(s);
    none()
}

fn display_width(s: &str) -> usize {
    s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

// 多項式 p を z のまわりで展開した係数 [p(z), p'(z), p''(z)/2!, …]（count 個）
fn taylor(p: &[C64], z: C64, count: usize) -> Vec<C64> {
    let mut coefficients = p.to_vec();
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        // 組立除法で (x − z) で割り、余りが次の係数
        let mut quotient = Vec::with_capacity(coefficients.len().saturating_sub(1));
        let mut acc = C64::new(0.0, 0.0);
        for &c in &coefficients {
            acc = acc * z + c;
            quotient.push(acc);
        }
        out.push(quotient.pop().unwrap_or(C64::new(0.0, 0.0)));
        coefficients = quotient;
    }
    out
}

/// 部分分数展開 b/a = Σ r/(s − p)^j + k。重根は (s − p), (s − p)², … の順
pub(crate) fn partial_fractions(b: &[f64], a: &[f64]) -> Result<(Vec<C64>, Vec<C64>, Vec<f64>)> {
    let a = poly::trim(a);
    if poly::is_zero(&a) {
        bail!("residue の分母が 0 です。", "The denominator in residue is 0.");
    }
    let mut b = poly::trim(b);
    let mut k = Vec::new();
    if b.len() >= a.len() && !poly::is_zero(&b) {
        let (q, r) = poly::divide(&b, &a)?;
        k = q;
        b = poly::trim(&r);
    }
    let roots = poly::roots_real(&a)?;
    // 近い根（相対 0.001 以内）は重根とみなす（MATLAB と同じ許容誤差）
    let mut groups: Vec<(C64, usize)> = Vec::new();
    for z in roots {
        match groups.iter_mut().find(|(p, _)| (*p - z).norm() <= 1e-3 * p.norm().max(1.0)) {
            Some((p, m)) => {
                *p = (*p * *m as f64 + z) / (*m + 1) as f64;
                *m += 1;
            }
            None => groups.push((z, 1)),
        }
    }
    groups.sort_by(|x, y| y.0.norm().partial_cmp(&x.0.norm()).unwrap_or(std::cmp::Ordering::Equal));
    let b_c: Vec<C64> = b.iter().map(|&c| C64::new(c, 0.0)).collect();
    let (mut residues, mut poles) = (Vec::new(), Vec::new());
    for (i, &(p, m)) in groups.iter().enumerate() {
        // Q(s) = a(s) / (s − p)^m（ほかの根から作る）
        let others: Vec<C64> =
            groups.iter().enumerate().filter(|(j, _)| *j != i).flat_map(|(_, &(q, n))| std::iter::repeat_n(q, n)).collect();
        let q: Vec<C64> = poly::from_roots(&others).into_iter().map(|c| c * a[0]).collect();
        let (bt, qt) = (taylor(&b_c, p, m), taylor(&q, p, m));
        // b/Q の展開の係数 f_j
        let mut f: Vec<C64> = Vec::with_capacity(m);
        for j in 0..m {
            let sum: C64 = (1..=j).map(|i| qt.get(i).copied().unwrap_or_default() * f[j - i]).sum();
            f.push((bt[j] - sum) / qt[0]);
        }
        for power in 1..=m {
            residues.push(f[m - power]);
            poles.push(p);
        }
    }
    Ok((residues, poles, k))
}

// [r, p, k] = residue(b, a)
fn residue(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("residue", &args, 2, 2)?;
    let (r, p, k) = partial_fractions(&coefficients(&args[0], pick("residue の分子", "the numerator in residue"))?, &coefficients(&args[1], pick("residue の分母", "the denominator in residue"))?)?;
    let k = if k.is_empty() { Array::empty() } else { Array::row(k) };
    Ok(vec![column(r).into(), column(p).into(), k.into()])
}

// [A, B, C, D] = tf2ss(num, den)、tf2ss(G)
fn tf2ss(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("tf2ss", &args, 1, 2)?;
    let ss = if args.len() == 1 {
        tf_arg(&args[0], "tf2ss")?.state_space()?
    } else {
        to_ss(&coefficients(&args[0], pick("分子", "the numerator"))?, &coefficients(&args[1], pick("分母", "the denominator"))?)?
    };
    Ok(vec![ss.a.into(), ss.b.into(), ss.c.into(), Array::scalar(ss.d).into()])
}

// [num, den] = ss2tf(A, B, C, D)（1 入力 1 出力）
fn ss2tf(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("ss2tf", &args, 4, 4)?;
    let a = array(&args, 0)?.clone();
    let b = array(&args, 1)?.clone();
    let c = array(&args, 2)?.clone();
    let d = array(&args, 3)?;
    let n = a.rows;
    if !a.is_square() || b.rows != n || b.cols != 1 || c.cols != n || c.rows != 1 || d.numel() != 1 {
        bail!("ss2tf は 1 入力 1 出力の A（n×n）、B（n×1）、C（1×n）、D（スカラー）にしてください。", "ss2tf needs a single-input single-output system: A (n×n), B (n×1), C (1×n) and D (scalar).");
    }
    if a.is_complex() || b.is_complex() || c.is_complex() || d.is_complex() {
        bail!("ss2tf の行列は実数にしてください。", "The matrices in ss2tf must be real.");
    }
    let (num, den) = to_tf(&StateSpace { a, b, c, d: d.data[0] })?;
    Ok(vec![Array::row(num).into(), Array::row(den).into()])
}

// 変換の方法: 'zoh'（既定）、'foh'、'tustin'、'prewarp'（次の引数が角周波数）、'matched'
fn method(args: &[Value], at: usize, name: &str) -> Result<Method> {
    let Some(value) = args.get(at) else { return Ok(Method::Zoh) };
    let text = text(value, pick("変換の方法", "the conversion method"))?.to_lowercase();
    let method = match text.as_str() {
        "zoh" => Method::Zoh,
        "foh" if name == "c2d" => Method::Foh,
        "tustin" => Method::Tustin(None),
        "matched" => Method::Matched,
        "prewarp" => {
            let Some(w) = args.get(at + 1) else { bail!("{name}(…, 'prewarp', wc) のように、角周波数を渡してください。", "Give the frequency, as in {name}(…, 'prewarp', wc).") };
            Method::Tustin(Some(number(w.array()?, pick("prewarp の角周波数", "the prewarp frequency"))?))
        }
        other => {
            let list = if name == "c2d" { "'zoh', 'foh', 'tustin', 'prewarp', 'matched'" } else { "'zoh', 'tustin', 'prewarp', 'matched'" };
            bail!("{name} の方法「{other}」は使えません（{list}）。", "Unknown method '{other}' for {name} ({list}).")
        }
    };
    if !matches!(method, Method::Tustin(Some(_))) && args.len() > at + 1 {
        bail!("{name} の引数が多すぎます。", "Too many arguments for {name}.");
    }
    Ok(method)
}

// c2d(G, Ts)、c2d(G, Ts, method)、c2d(G, Ts, 'prewarp', wc)
fn c2d(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("c2d", &args, 2, 4)?;
    let g = tf_arg(&args[0], "c2d")?;
    let ts = number(array(&args, 1)?, pick("サンプル時間", "the sample time"))?;
    one(discretize::c2d(&g, ts, method(&args, 2, "c2d")?)?)
}

// d2c(Gd)、d2c(Gd, method)、d2c(Gd, 'prewarp', wc)
fn d2c(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("d2c", &args, 1, 3)?;
    let g = tf_arg(&args[0], "d2c")?;
    one(discretize::d2c(&g, method(&args, 1, "d2c")?)?)
}

// 図のファイルを読む（拡張子を省くと .mld）
fn load_diagram(interp: &Interp, file: &str) -> Result<(std::path::PathBuf, diagram::Diagram)> {
    let mut path = super::files::resolve_path(interp, file);
    if !path.exists() && path.extension().is_none() {
        path = path.with_extension("mld");
    }
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => bail!("図のファイル「{}」を読めません（{e}）。", "Cannot read the diagram file '{}' ({e}).", path.display()),
    };
    let diagram = diagram::parse(&content).map_err(|mut e| {
        e.message = format!("{}: {}", path.display(), e.message);
        e
    })?;
    Ok((path, diagram))
}

// sim(file): From Workspace の信号で図をシミュレーションし、To Workspace の変数に入れる
fn sim(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("sim", &args, 1, 1)?;
    let file = text(&args[0], pick("sim の図のファイル", "the diagram file in sim"))?;
    let (path, diagram) = load_diagram(interp, &file)?;
    diagram::simulate(interp, &diagram, &diagram::Place::of_file(&path))?;
    none()
}

// T = diagtf(file, 'R', 'Y')、diagtf(file, 'R', 'Y', 'symbolic')（記号の形を文字で）。ブロック線図の入力から出力への伝達関数
fn diagtf(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("diagtf", &args, 3, 4)?;
    let file = text(&args[0], pick("diagtf の図のファイル", "the diagram file in diagtf"))?;
    let input = text(&args[1], pick("diagtf の入力", "the input in diagtf"))?;
    let output = text(&args[2], pick("diagtf の出力", "the output in diagtf"))?;
    let symbolic = match args.get(3) {
        None => false,
        Some(v) => match text(v, pick("diagtf の 4 番目の引数", "the 4th argument of diagtf"))?.to_lowercase().as_str() {
            "symbolic" => true,
            "numeric" => false,
            other => bail!("diagtf の 4 番目の引数「{other}」は使えません（'symbolic' か 'numeric'）。", "Unknown 4th argument '{other}' for diagtf (use 'symbolic' or 'numeric')."),
        },
    };
    let (path, diagram) = load_diagram(interp, &file)?;
    let input_id = diagram::find_input(&diagram, &input)?;
    let target = diagram::find_output(&diagram, &output)?;
    let derivation = diagram::derive(&diagram, &input_id, &target);
    let Some(derived) = derivation.result else {
        let mut message = derivation.error.unwrap_or_default();
        for issue in &derivation.issues {
            // 「ブロック「G」の入力が未接続です」、"Block 'G' has an unconnected input"
            let label = issue.label.as_deref().map(|l| tr!("「{l}」", " '{l}'")).unwrap_or_default();
            message.push_str(&format!("\n{}{label}{}{}", issue.subject, pick("", " "), issue.message));
        }
        bail!("{message}", "{message}");
    };
    if symbolic {
        return one(Array::text(&diagram::fraction_text(&derived.numerator, &derived.denominator)));
    }
    one(diagram::numeric(interp, &diagram, &derived, &diagram::Place::of_file(&path))?)
}
