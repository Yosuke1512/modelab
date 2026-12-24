// 伝達関数（1 入力 1 出力）。係数は降べきに、入力したままの形で持つ（約分しない、分母の先頭を 1 にしない）。
// 演算の結果も約分しない（MATLAB と同じ）。約分は minreal で行う。

use crate::ast::BinOp;
use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::polynomial as poly;
use crate::value::{Array, C64, Value};
use crate::tr;
use crate::lang::pick;

#[derive(Debug, Clone, PartialEq)]
pub struct Tf {
    pub num: Vec<f64>,
    pub den: Vec<f64>,
    // サンプル時間。None は連続時間
    pub ts: Option<f64>,
}

/// 状態空間の表現（可制御正準形）。a は n×n、b は n×1、c は 1×n
#[derive(Debug, Clone, PartialEq)]
pub struct StateSpace {
    pub a: Array,
    pub b: Array,
    pub c: Array,
    pub d: f64,
}

const ZERO: C64 = C64::new(0.0, 0.0);

impl Tf {
    pub fn new(num: Vec<f64>, den: Vec<f64>, ts: Option<f64>) -> Result<Self> {
        if num.iter().chain(&den).any(|c| !c.is_finite()) {
            bail!("伝達関数の係数に Inf や NaN は使えません。", "Transfer function coefficients cannot be Inf or NaN.");
        }
        if poly::is_zero(&den) {
            bail!("伝達関数の分母が 0 です。", "The denominator of the transfer function is 0.");
        }
        if let Some(t) = ts
            && !(t > 0.0 && t.is_finite())
        {
            bail!("サンプル時間は正の数にしてください（{}）。", "The sample time must be positive ({}).", fmt_g(t, 5));
        }
        let num = if num.is_empty() { vec![0.0] } else { poly::trim(&num) };
        Ok(Self { num, den: poly::trim(&den), ts })
    }

    /// 定数のゲイン
    pub fn gain(k: f64, ts: Option<f64>) -> Self {
        Self { num: vec![k], den: vec![1.0], ts }
    }

    pub fn variable(&self) -> &'static str {
        if self.ts.is_some() { "z" } else { "s" }
    }

    pub fn is_discrete(&self) -> bool {
        self.ts.is_some()
    }

    // 2 つの伝達関数を組み合わせられるか（連続どうしか、同じサンプル時間の離散どうし）
    fn common_ts(&self, other: &Tf) -> Result<Option<f64>> {
        match (self.ts, other.ts) {
            (None, None) => Ok(None),
            (Some(a), Some(b)) if a == b => Ok(Some(a)),
            (Some(a), Some(b)) => bail!("サンプル時間の違う伝達関数は組み合わせられません（{} と {}）。", "Cannot combine transfer functions with different sample times ({} and {}).", fmt_g(a, 5), fmt_g(b, 5)),
            _ => bail!("連続時間と離散時間の伝達関数は組み合わせられません。", "Cannot combine continuous-time and discrete-time transfer functions."),
        }
    }

    pub fn neg(&self) -> Tf {
        Tf { num: poly::scale(&self.num, -1.0), den: self.den.clone(), ts: self.ts }
    }

    pub fn add(&self, other: &Tf) -> Result<Tf> {
        let ts = self.common_ts(other)?;
        // 分母が同じなら、分子どうしを足す。違えば通分する（約分はしない）
        if self.den == other.den {
            return Tf::new(poly::add(&self.num, &other.num, 1.0), self.den.clone(), ts);
        }
        let num = poly::add(&poly::multiply(&self.num, &other.den), &poly::multiply(&other.num, &self.den), 1.0);
        Tf::new(num, poly::multiply(&self.den, &other.den), ts)
    }

    pub fn sub(&self, other: &Tf) -> Result<Tf> {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Tf) -> Result<Tf> {
        let ts = self.common_ts(other)?;
        Tf::new(poly::multiply(&self.num, &other.num), poly::multiply(&self.den, &other.den), ts)
    }

    pub fn div(&self, other: &Tf) -> Result<Tf> {
        let ts = self.common_ts(other)?;
        if poly::is_zero(&other.num) {
            bail!("伝達関数を 0 で割ることはできません。", "Cannot divide a transfer function by 0.");
        }
        Tf::new(poly::multiply(&self.num, &other.den), poly::multiply(&self.den, &other.num), ts)
    }

    pub fn powi(&self, k: i32) -> Result<Tf> {
        let base = if k < 0 { Tf::gain(1.0, self.ts).div(self)? } else { self.clone() };
        let mut result = Tf::gain(1.0, self.ts);
        for _ in 0..k.unsigned_abs() {
            result = result.mul(&base)?;
        }
        Ok(result)
    }

    /// feedback(G, H, sign): G / (1 − sign·G·H)。sign は −1 で負帰還（MATLAB と同じく余分な因子を作らない形）
    pub fn feedback(&self, h: &Tf, sign: f64) -> Result<Tf> {
        let ts = self.common_ts(h)?;
        let num = poly::multiply(&self.num, &h.den);
        let den = poly::add(&poly::multiply(&self.den, &h.den), &poly::multiply(&self.num, &h.num), -sign);
        Tf::new(num, den, ts)
    }

    /// x での値（num(x)/den(x)）
    pub fn eval(&self, x: C64) -> C64 {
        poly::eval(&self.num, x) / poly::eval(&self.den, x)
    }

    /// 角周波数 w [rad/s] での周波数応答。連続は s = jw、離散は z = e^{jwT}
    pub fn freq(&self, w: f64) -> C64 {
        match self.ts {
            None => self.eval(C64::new(0.0, w)),
            Some(t) => self.eval(C64::from_polar(1.0, w * t)),
        }
    }

    pub fn poles(&self) -> Result<Vec<C64>> {
        poly::roots_real(&self.den)
    }

    pub fn zeros(&self) -> Result<Vec<C64>> {
        if poly::is_zero(&self.num) {
            return Ok(Vec::new());
        }
        poly::roots_real(&self.num)
    }

    /// 直流ゲイン（連続は G(0)、離散は G(1)）
    pub fn dc_gain(&self) -> f64 {
        let x = if self.is_discrete() { C64::new(1.0, 0.0) } else { ZERO };
        let (n, d) = (poly::eval(&self.num, x).re, poly::eval(&self.den, x).re);
        if d == 0.0 { if n == 0.0 { f64::NAN } else { f64::INFINITY * n.signum() } } else { n / d }
    }

    /// 安定か（連続は極の実部がすべて負、離散は極の絶対値がすべて 1 未満）
    pub fn is_stable(&self) -> Result<bool> {
        let poles = self.poles()?;
        Ok(if self.is_discrete() { poles.iter().all(|p| p.norm() < 1.0) } else { poles.iter().all(|p| p.re < 0.0) })
    }

    /// 近い極と零点を打ち消した、分母の先頭が 1 の伝達関数
    pub fn minreal(&self, tol: Option<f64>) -> Result<Tf> {
        if poly::is_zero(&self.num) {
            return Ok(Tf { num: vec![0.0], den: vec![1.0], ts: self.ts });
        }
        let mut zeros = self.zeros()?;
        let mut poles = self.poles()?;
        let gain = self.num[0] / self.den[0];
        let tol = tol.unwrap_or(f64::EPSILON.sqrt());
        let mut k = 0;
        while k < zeros.len() {
            let z = zeros[k];
            let scale = z.norm().max(1.0);
            match poles.iter().position(|p| (*p - z).norm() <= tol * scale) {
                Some(j) => {
                    poles.swap_remove(j);
                    zeros.swap_remove(k);
                }
                None => k += 1,
            }
        }
        let num = poly::scale(&poly::real_from_roots(&zeros), gain);
        Tf::new(num, poly::real_from_roots(&poles), self.ts)
    }

    /// 相対次数（分母の次数 − 分子の次数）。負ならプロパーでない
    pub fn relative_degree(&self) -> isize {
        poly::degree(&self.den) as isize - if poly::is_zero(&self.num) { 0 } else { poly::degree(&self.num) as isize }
    }

    /// 可制御正準形（MATLAB の tf2ss と同じ形）。プロパーでなければエラー
    pub fn state_space(&self) -> Result<StateSpace> {
        tf2ss(&self.num, &self.den)
    }

    /// 分子と分母を 2 行に分けた表示と、連続・離散の別
    pub fn display_body(&self) -> String {
        let v = self.variable();
        let num = polynomial_text(&self.num, v, true);
        let mut s = String::new();
        if self.den == [1.0] {
            s.push_str(&format!("  {num}\n"));
        } else {
            let den = polynomial_text(&self.den, v, true);
            let width = num.chars().count().max(den.chars().count());
            let pad = |t: &str| " ".repeat((width - t.chars().count()) / 2) + t;
            s.push_str(&format!("  {}\n  {}\n  {}\n", pad(&num), "-".repeat(width), pad(&den)));
        }
        s.push('\n');
        match self.ts {
            None if self.den == [1.0] && self.num.len() == 1 => s.push_str(pick("静的なゲイン\n", "Static gain.\n")),
            None => s.push_str(pick("連続時間の伝達関数\n", "Continuous-time transfer function.\n")),
            Some(t) => s.push_str(&tr!("サンプル時間: {} 秒\n離散時間の伝達関数\n", "Sample time: {} seconds\nDiscrete-time transfer function.\n", fmt_g(t, 5))),
        }
        s
    }

    /// 1 行の短い表示（変数ブラウザ用）: 1/(s^2+2s+1)
    pub fn compact(&self) -> String {
        let v = self.variable();
        let terms = |p: &[f64]| p.iter().filter(|&&c| c != 0.0).count();
        let wrap = |p: &[f64]| {
            let t = polynomial_text(p, v, false);
            if terms(p) > 1 { format!("({t})") } else { t }
        };
        if self.den == [1.0] {
            return polynomial_text(&self.num, v, false);
        }
        format!("{}/{}", wrap(&self.num), wrap(&self.den))
    }
}

impl Tf {
    /// TeX の形（\frac{0.5 s^{2} + 2 s + 1}{s^{3} + 2.5 s^{2} + 3 s + 1}）。係数は有効数字 4 桁
    pub fn tex(&self) -> String {
        let v = self.variable();
        let num = polynomial_tex(&self.num, v);
        if self.den == [1.0] {
            return num;
        }
        format!("\\frac{{{num}}}{{{}}}", polynomial_tex(&self.den, v))
    }
}

// 係数の TeX（1.5e-05 → 1.5 \times 10^{-5}）
fn number_tex(x: f64) -> String {
    let text = fmt_g(x, 4);
    match text.split_once('e') {
        Some((mantissa, exponent)) => {
            let exponent: i32 = exponent.parse().unwrap_or(0);
            if mantissa == "1" { format!("10^{{{exponent}}}") } else { format!("{mantissa} \\times 10^{{{exponent}}}") }
        }
        None => text,
    }
}

/// 多項式の TeX（s^{2} + 2 s + 1）
pub fn polynomial_tex(p: &[f64], v: &str) -> String {
    let degree = p.len() - 1;
    let mut s = String::new();
    for (i, &c) in p.iter().enumerate() {
        if c == 0.0 {
            continue;
        }
        let power = degree - i;
        if s.is_empty() {
            if c < 0.0 {
                s.push('-');
            }
        } else {
            s.push_str(if c < 0.0 { " - " } else { " + " });
        }
        let magnitude = c.abs();
        let variable = match power {
            0 => String::new(),
            1 => v.to_string(),
            k => format!("{v}^{{{k}}}"),
        };
        if power == 0 || magnitude != 1.0 {
            s.push_str(&number_tex(magnitude));
            if power > 0 {
                s.push(' ');
            }
        }
        s.push_str(&variable);
    }
    if s.is_empty() { "0".into() } else { s }
}

/// 多項式の表示（s^2 + 2 s + 1）。spaced でなければ空白を詰める（s^2+2s+1）
pub fn polynomial_text(p: &[f64], v: &str, spaced: bool) -> String {
    let degree = p.len() - 1;
    let mut s = String::new();
    for (i, &c) in p.iter().enumerate() {
        if c == 0.0 {
            continue;
        }
        let power = degree - i;
        let sign = if c < 0.0 { '-' } else { '+' };
        if s.is_empty() {
            if c < 0.0 {
                s.push('-');
            }
        } else if spaced {
            s.push_str(&format!(" {sign} "));
        } else {
            s.push(sign);
        }
        let magnitude = c.abs();
        let variable = match power {
            0 => String::new(),
            1 => v.to_string(),
            k => format!("{v}^{k}"),
        };
        if power == 0 || magnitude != 1.0 {
            s.push_str(&fmt_g(magnitude, 4));
            if power > 0 && spaced {
                s.push(' ');
            }
        }
        s.push_str(&variable);
    }
    if s.is_empty() { "0".into() } else { s }
}

/// 可制御正準形 A = [−a₁/a₀ … ; I 0]、B = [1; 0; …]、C = b − b₀·a（正規化した後）、D = b₀
pub fn tf2ss(num: &[f64], den: &[f64]) -> Result<StateSpace> {
    let den = poly::trim(den);
    let num = poly::trim(num);
    if poly::is_zero(&den) {
        bail!("分母が 0 です。", "The denominator is 0.");
    }
    let n = den.len() - 1;
    if !poly::is_zero(&num) && num.len() > den.len() {
        bail!("分子の次数が分母より高い（プロパーでない）伝達関数は、状態空間にできません。", "An improper transfer function (numerator degree higher than the denominator) has no state-space form.");
    }
    let a0 = den[0];
    let den: Vec<f64> = den.iter().map(|c| c / a0).collect();
    // 分子を分母と同じ長さにそろえる
    let mut b = vec![0.0; n + 1 - num.len().min(n + 1)];
    b.extend(num.iter().map(|c| c / a0));
    let d = b[0];
    let mut a = Array::zeros(n, n);
    for j in 0..n {
        a.data[j * n] = -den[j + 1];
    }
    for i in 1..n {
        a.data[(i - 1) * n + i] = 1.0;
    }
    let mut bm = Array::zeros(n, 1);
    if n > 0 {
        bm.data[0] = 1.0;
    }
    let c = Array::row((0..n).map(|j| b[j + 1] - d * den[j + 1]).collect());
    Ok(StateSpace { a, b: bm, c, d })
}

/// 状態空間から伝達関数: num = poly(A − B C) − poly(A) + D·poly(A)、den = poly(A)
pub fn ss2tf(ss: &StateSpace) -> Result<(Vec<f64>, Vec<f64>)> {
    let n = ss.a.rows;
    if n == 0 {
        return Ok((vec![ss.d], vec![1.0]));
    }
    let char_poly = |m: &Array| -> Result<Vec<f64>> {
        let (values, _) = crate::linalg::eig(m, false)?;
        Ok(poly::real_from_roots(&values))
    };
    let den = char_poly(&ss.a)?;
    let bc = crate::ops::matmul(&ss.b, &ss.c)?;
    let mut a_minus_bc = ss.a.clone();
    for (x, y) in a_minus_bc.data.iter_mut().zip(&bc.data) {
        *x -= y;
    }
    let p = char_poly(&a_minus_bc)?;
    let num = poly::add(&poly::add(&p, &den, -1.0), &poly::scale(&den, ss.d), 1.0);
    // 丸めの誤差でできた、ほぼ 0 の係数を 0 にする
    let largest = num.iter().chain(&den).fold(0.0_f64, |m, c| m.max(c.abs()));
    let clean = |v: Vec<f64>| v.into_iter().map(|c| if c.abs() <= 1e-12 * largest { 0.0 } else { c }).collect();
    Ok((clean(num), den))
}

// ==== 言語の演算子 ====

// 演算の相手を伝達関数にする（スカラーの数値は定数のゲイン）
fn as_tf(value: &Value, ts: Option<f64>) -> Result<Tf> {
    match value {
        Value::Tf(tf) => Ok((**tf).clone()),
        Value::Array(a) if a.is_scalar() && !a.is_complex() => Ok(Tf::gain(a.data[0], ts)),
        Value::Array(a) if a.is_scalar() => {
            bail!("伝達関数と複素数は組み合わせられません（係数は実数だけです）。", "Cannot combine a transfer function with a complex number (coefficients must be real).")
        }
        Value::Array(a) => bail!("伝達関数と {} の行列は組み合わせられません（スカラーの数値か伝達関数にしてください）。", "Cannot combine a transfer function with a {} matrix (use a scalar or a transfer function).", a.size_text()),
        other => bail!("伝達関数と {} は組み合わせられません。", "Cannot combine a transfer function with {}.", other.class_name()),
    }
}

/// 伝達関数を含む二項演算（+ − * / \ ^）
pub fn binary(op: BinOp, a: &Value, b: &Value) -> Result<Value> {
    let ts = match (a, b) {
        (Value::Tf(t), _) | (_, Value::Tf(t)) => t.ts,
        _ => None,
    };
    if matches!(op, BinOp::Pow | BinOp::ElemPow) {
        let base = as_tf(a, ts)?;
        let exponent = match b {
            Value::Array(e) if e.is_scalar() && e.data[0].fract() == 0.0 && e.data[0].abs() <= 64.0 => e.data[0] as i32,
            _ => bail!("伝達関数の累乗は、整数の指数（-64〜64）だけ使えます。", "A transfer function can only be raised to an integer power (-64 to 64)."),
        };
        return Ok(base.powi(exponent)?.into());
    }
    let (x, y) = (as_tf(a, ts)?, as_tf(b, ts)?);
    let result = match op {
        BinOp::Add => x.add(&y)?,
        BinOp::Sub => x.sub(&y)?,
        BinOp::Mul | BinOp::ElemMul => x.mul(&y)?,
        BinOp::Div | BinOp::ElemDiv => x.div(&y)?,
        BinOp::LeftDiv | BinOp::ElemLeftDiv => y.div(&x)?,
        other => bail!("伝達関数に「{}」は使えません。", "The operator '{}' cannot be used with transfer functions.", other.symbol()),
    };
    Ok(result.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tf(num: &[f64], den: &[f64]) -> Tf {
        Tf::new(num.to_vec(), den.to_vec(), None).unwrap()
    }

    #[test]
    fn arithmetic() {
        let g = tf(&[1.0], &[1.0, 2.0, 1.0]);
        let closed = g.mul(&Tf::gain(2.0, None)).unwrap().feedback(&Tf::gain(1.0, None), -1.0).unwrap();
        assert_eq!((closed.num.clone(), closed.den.clone()), (vec![2.0], vec![1.0, 2.0, 3.0]));
        let s = tf(&[1.0, 0.0], &[1.0]);
        let built = Tf::gain(1.0, None)
            .div(&s.powi(2).unwrap().add(&s.mul(&Tf::gain(2.0, None)).unwrap()).unwrap().add(&Tf::gain(1.0, None)).unwrap())
            .unwrap();
        assert_eq!((built.num, built.den), (vec![1.0], vec![1.0, 2.0, 1.0]));
        assert!(tf(&[1.0], &[1.0]).add(&Tf::gain(1.0, Some(0.1))).is_err());
    }

    #[test]
    fn display() {
        assert_eq!(polynomial_text(&[1.0, 2.0, 1.0], "s", true), "s^2 + 2 s + 1");
        assert_eq!(polynomial_text(&[-1.0, 0.0, 0.5], "s", true), "-s^2 + 0.5");
        assert_eq!(polynomial_text(&[2.0, -1.0], "z", false), "2z-1");
        assert_eq!(tf(&[1.0], &[1.0, 2.0, 1.0]).compact(), "1/(s^2+2s+1)");
        assert_eq!(tf(&[1.0], &[1.0, 2.0, 1.0]).display_body(), "        1\n  -------------\n  s^2 + 2 s + 1\n\n連続時間の伝達関数\n");
    }

    #[test]
    fn tex() {
        assert_eq!(tf(&[0.5, 2.0, 1.0], &[1.0, 2.5, 3.0, 1.0]).tex(), "\\frac{0.5 s^{2} + 2 s + 1}{s^{3} + 2.5 s^{2} + 3 s + 1}");
        assert_eq!(tf(&[-1.5e-5, 0.0], &[1.0]).tex(), "-1.5 \\times 10^{-5} s");
        assert_eq!(Tf::new(vec![1.0], vec![1.0, -0.5], Some(0.1)).unwrap().tex(), "\\frac{1}{z - 0.5}");
    }

    #[test]
    fn state_space_round_trip() {
        let g = tf(&[1.0, 3.0], &[2.0, 4.0, 6.0]);
        let ss = g.state_space().unwrap();
        assert_eq!(ss.a.data, [-2.0, 1.0, -3.0, 0.0]);
        assert_eq!(ss.c.data, [0.5, 1.5]);
        let (num, den) = ss2tf(&ss).unwrap();
        assert!((num[1] - 0.5).abs() < 1e-12 && (num[2] - 1.5).abs() < 1e-12 && num[0].abs() < 1e-12);
        assert!((den[1] - 2.0).abs() < 1e-12 && (den[2] - 3.0).abs() < 1e-12);
    }

    #[test]
    fn minreal_cancels() {
        let g = tf(&[1.0, 1.0], &[1.0, 3.0, 2.0]).minreal(None).unwrap();
        assert!((g.den[1] - 2.0).abs() < 1e-12 && g.num.len() == 1);
    }
}
