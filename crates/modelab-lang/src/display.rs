// 値の表示。MATLAB の format short / long、loose / compact に合わせる。

use crate::value::{Array, Class, Record, Value};
use crate::tr;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Format {
    // 15 桁（format long）。false なら 4 桁（format short）
    pub long: bool,
    // 空行を詰める（format compact）
    pub compact: bool,
}

impl Format {
    fn gap(self) -> &'static str {
        if self.compact { "\n" } else { "\n\n" }
    }
}

/// 「x = …」の形の表示
pub fn named(name: &str, value: &Value, format: Format) -> String {
    let gap = format.gap();
    let mut s = format!("{name} ={gap}");
    match value {
        Value::Array(a) => s.push_str(&body(a, format, true)),
        Value::Func(f) => s.push_str(&format!("  function_handle with value:{gap}    {}\n", f.text())),
        Value::Exception(e) => s.push_str(&format!(
            "  MException with properties:{gap}    identifier: '{}'\n       message: '{}'\n",
            e.identifier, e.message
        )),
        Value::Tf(tf) => s.push_str(&tf.display_body()),
        Value::Record(r) => s.push_str(&format!("  struct with fields:{gap}{}", record_fields(r))),
    }
    if !format.compact {
        s.push('\n');
    }
    s
}

// 構造体のフィールドを「名前: 値」の形で、名前の右をそろえて並べる
fn record_fields(r: &Record) -> String {
    let width = r.fields.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0) + 4;
    r.fields.iter().map(|(k, v)| format!("{k:>width$}: {}\n", field_text(v))).collect()
}

fn field_text(v: &Value) -> String {
    match v {
        Value::Array(a) if a.class == Class::Char && a.rows <= 1 => format!("'{}'", a.to_text()),
        Value::Array(a) if a.is_scalar() && !a.is_complex() => {
            let x = a.data[0];
            if a.class == Class::Logical || x.fract() == 0.0 || !x.is_finite() {
                fmt_g(x, 5)
            } else if (1e-3..1e3).contains(&x.abs()) {
                format!("{x:.4}")
            } else {
                exp_text(x, 4)
            }
        }
        Value::Array(a) if a.is_empty() => "[]".into(),
        Value::Array(a) if a.numel() <= 6 => preview(v),
        other => format!("[{} {}]", other.size_text(), other.class_name()),
    }
}

/// disp の表示（名前を付けない）
pub fn disp(value: &Value, format: Format) -> String {
    match value {
        Value::Array(a) => body(a, format, false),
        Value::Func(f) => format!("{}\n", f.text()),
        Value::Exception(e) => format!("{}\n", e.message),
        Value::Tf(tf) => tf.display_body(),
        Value::Record(r) => record_fields(r),
    }
}

fn body(a: &Array, format: Format, named: bool) -> String {
    let gap = format.gap();
    if a.is_empty() {
        if !named {
            return String::new();
        }
        if a.rows == 0 && a.cols == 0 && a.class == Class::Double {
            return "     []\n".into();
        }
        let (r, c) = (a.rows, a.cols);
        if a.class == Class::Char {
            return format!("  {r}×{c} empty char array\n");
        }
        let kind = if r == 1 {
            "row vector"
        } else if c == 1 {
            "column vector"
        } else {
            "matrix"
        };
        return format!("  {r}×{c} empty {} {kind}\n", a.class.name());
    }
    match a.class {
        Class::Char => {
            let rows: Vec<String> = (0..a.rows).map(|r| a.row_text(r)).collect();
            if !named {
                return rows.iter().map(|t| format!("{t}\n")).collect();
            }
            let quoted: String = rows.iter().map(|t| format!("    '{t}'\n")).collect();
            if a.rows == 1 { quoted } else { format!("  {} char array{gap}{quoted}", a.size_text()) }
        }
        Class::Logical => {
            let cells: Vec<String> = a.data.iter().map(|&x| int_text(x)).collect();
            let lines = grid(a, &cells, 4);
            if !named {
                return lines;
            }
            let header = if a.is_scalar() { "  logical".to_string() } else { format!("  {} logical array", a.size_text()) };
            format!("{header}{gap}{lines}")
        }
        Class::Double if a.is_complex() => complex_body(a, format),
        Class::Double => double_body(a, format),
    }
}

fn double_body(a: &Array, format: Format) -> String {
    let finite: Vec<f64> = a.data.iter().copied().filter(|x| x.is_finite()).collect();
    // 整数だけなら小数点なしで書く。3 桁までは 6 文字、4 桁以上は 12 文字の幅（MATLAB と同じ）。10 億以上は指数表記
    if finite.iter().all(|x| x.fract() == 0.0 && x.abs() < 1e9) {
        let cells: Vec<String> = a.data.iter().map(|&x| int_text(x)).collect();
        let digits = cells.iter().map(|c| c.trim_start_matches('-').len()).max().unwrap_or(1);
        return grid(a, &cells, if digits <= 3 { 6 } else { 12 });
    }
    let decimals = if format.long { 15 } else { 4 };
    let field = if format.long { 20 } else { 10 };
    let max = finite.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let small_or_large = !(1e-3..1e3).contains(&max);
    if a.is_scalar() {
        let x = a.data[0];
        if small_or_large {
            let field = if format.long { 25 } else { 13 };
            return format!("{:>field$}\n", exp_text(x, decimals));
        }
        return format!("{:>field$}\n", format!("{x:.decimals$}"));
    }
    // 大きさのそろわない値は、共通の倍率でくくる（1.0e+03 *）。ちょうど 0 の要素は「0」とだけ書く
    let exponent = if small_or_large && max > 0.0 { max.log10().floor() as i32 } else { 0 };
    let scale = 10_f64.powi(exponent);
    let cells: Vec<String> =
        a.data.iter().map(|&x| if x.is_finite() && x != 0.0 { format!("{:.decimals$}", x / scale) } else { int_text(x) }).collect();
    let mut s = String::new();
    if exponent != 0 {
        s.push_str(&format!("   1.0e{} *{}", exponent_text(exponent), format.gap()));
    }
    s.push_str(&grid(a, &cells, field));
    s
}

// 複素数の行列。実部と虚部を「1.0000 + 2.0000i」の形で書き、列ごとに桁をそろえる
fn complex_body(a: &Array, format: Format) -> String {
    let decimals = if format.long { 15 } else { 4 };
    let imag = a.imag.as_deref().unwrap_or(&[]);
    let max = a.data.iter().chain(imag).filter(|x| x.is_finite()).fold(0.0_f64, |m, x| m.max(x.abs()));
    let small_or_large = max > 0.0 && !(1e-3..1e3).contains(&max);
    // スカラーは指数表記、行列は共通の倍率でくくる
    let exponent_form = small_or_large && a.is_scalar();
    let exponent = if small_or_large && !a.is_scalar() { max.log10().floor() as i32 } else { 0 };
    let scale = 10_f64.powi(exponent);
    let text = |x: f64| {
        if !x.is_finite() {
            int_text(x)
        } else if exponent_form {
            exp_text(x, decimals)
        } else {
            format!("{:.decimals$}", x / scale)
        }
    };
    let parts: Vec<(String, char, String)> = (0..a.numel())
        .map(|i| {
            let (re, im) = (a.data[i], a.im(i));
            let negative = im < 0.0 || (im == 0.0 && im.is_sign_negative());
            (text(re), if negative { '-' } else { '+' }, text(im.abs()))
        })
        .collect();
    let re_width = parts.iter().map(|(re, _, _)| re.trim_start_matches('-').len()).max().unwrap_or(1) + 3;
    let im_width = parts.iter().map(|(_, _, im)| im.len()).max().unwrap_or(1);
    let mut s = String::new();
    if exponent != 0 {
        s.push_str(&format!("   1.0e{} *{}", exponent_text(exponent), format.gap()));
    }
    for r in 0..a.rows {
        for c in 0..a.cols {
            let (re, sign, im) = &parts[c * a.rows + r];
            s.push_str(&format!("{re:>re_width$} {sign} {im:>im_width$}i"));
        }
        s.push('\n');
    }
    s
}

fn grid(a: &Array, cells: &[String], field: usize) -> String {
    let mut s = String::new();
    for r in 0..a.rows {
        for c in 0..a.cols {
            s.push_str(&format!("{:>field$}", cells[c * a.rows + r]));
        }
        s.push('\n');
    }
    s
}

fn int_text(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Inf" } else { "-Inf" }.into()
    } else {
        format!("{}", x as i64)
    }
}

fn exponent_text(e: i32) -> String {
    format!("{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

// 1.2345e+03 の形
pub(crate) fn exp_text(x: f64, decimals: usize) -> String {
    let s = format!("{x:.decimals$e}");
    let (mantissa, exponent) = s.split_once('e').expect("指数表記には e がある");
    format!("{mantissa}e{}", exponent_text(exponent.parse().unwrap_or(0)))
}

fn trim_zeros(s: &str) -> String {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
}

/// 有効数字 sig 桁の短い表記（C の %g に近い）
pub fn fmt_g(x: f64, sig: usize) -> String {
    if x.is_nan() || x.is_infinite() {
        return int_text(x);
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.fract() == 0.0 && x.abs() < 1e15 {
        return format!("{}", x as i64);
    }
    let exponent = x.abs().log10().floor() as i32;
    if exponent < -4 || exponent >= sig as i32 {
        let s = format!("{:.*e}", sig - 1, x);
        let (mantissa, e) = s.split_once('e').expect("指数表記には e がある");
        return format!("{}e{}", trim_zeros(mantissa), exponent_text(e.parse().unwrap_or(0)));
    }
    let decimals = (sig as i32 - 1 - exponent).max(0) as usize;
    trim_zeros(&format!("{x:.decimals$}"))
}

/// 変数ブラウザの「値」の列
pub fn preview(value: &Value) -> String {
    let a = match value {
        Value::Array(a) => a,
        Value::Func(f) => return f.text(),
        Value::Exception(e) => return e.message.clone(),
        Value::Tf(tf) => return tf.compact(),
        Value::Record(r) => return tr!("1×1 struct（{} 個のフィールド）", "1×1 struct with {} fields", r.fields.len()),
    };
    if a.class == Class::Char && a.rows <= 1 {
        return format!("'{}'", if a.rows == 1 { a.row_text(0) } else { String::new() });
    }
    if a.is_empty() {
        return "[]".into();
    }
    let cell = |i: usize| {
        let (re, im) = (a.data[i], a.im(i));
        if !a.is_complex() {
            return fmt_g(re, 5);
        }
        let sign = if im < 0.0 { '-' } else { '+' };
        format!("{}{sign}{}i", fmt_g(re, 5), fmt_g(im.abs(), 5))
    };
    if a.is_scalar() {
        return cell(0);
    }
    if a.numel() <= 10 && a.class != Class::Char {
        let rows: Vec<String> =
            (0..a.rows).map(|r| (0..a.cols).map(|c| cell(c * a.rows + r)).collect::<Vec<_>>().join(",")).collect();
        return format!("[{}]", rows.join(";"));
    }
    let complex = if a.is_complex() { crate::lang::pick("（複素数）", " (complex)") } else { "" };
    format!("{} {}{complex}", a.size_text(), a.class.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_g() {
        assert_eq!(fmt_g(std::f64::consts::PI, 5), "3.1416");
        assert_eq!(fmt_g(0.5, 5), "0.5");
        assert_eq!(fmt_g(123456.7, 5), "1.2346e+05");
        assert_eq!(fmt_g(0.00001234, 5), "1.234e-05");
        assert_eq!(fmt_g(-2.0, 5), "-2");
    }
}
