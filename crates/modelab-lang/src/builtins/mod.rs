// 組み込み関数。名前から関数を引く表と、引数を読むための共通の部品。
// 種類ごとにファイルを分ける（core: 言語・ワークスペース、files: フォルダとファイル、matrix: 行列を作る・並べ替える、
// elementary: 初等関数、reduce: 集計、linalg: 線形代数、strings: 文字列と書式、graphics: 図）。

mod core;
mod elementary;
mod files;
mod graphics;
mod linalg;
mod matrix;
mod reduce;
pub(crate) mod strings;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::value::{Array, Class, Value};

/// 組み込み関数。引数と、求める出力の数（nargout）を受け取る
pub(crate) type Builtin = fn(&mut Interp, Vec<Value>, usize) -> Result<Vec<Value>>;

const TABLES: &[&[(&str, Builtin)]] = &[
    core::TABLE,
    files::TABLE,
    matrix::TABLE,
    elementary::TABLE,
    reduce::TABLE,
    linalg::TABLE,
    strings::TABLE,
    graphics::TABLE,
];

fn table() -> &'static HashMap<&'static str, Builtin> {
    static TABLE: OnceLock<HashMap<&'static str, Builtin>> = OnceLock::new();
    TABLE.get_or_init(|| TABLES.iter().flat_map(|t| t.iter().copied()).collect())
}

pub(crate) fn lookup(name: &str) -> Option<Builtin> {
    table().get(name).copied()
}

/// 組み込み関数の名前（補完に使う）
pub fn names() -> Vec<&'static str> {
    let mut names: Vec<&str> = table().keys().copied().collect();
    names.sort_unstable();
    names
}

// ==== 引数を読む部品 ====

pub(crate) fn arity(name: &str, args: &[Value], min: usize, max: usize) -> Result<()> {
    if args.len() < min || args.len() > max {
        let expected = if min == max {
            format!("{min} 個")
        } else if max == usize::MAX {
            format!("{min} 個以上")
        } else {
            format!("{min}〜{max} 個")
        };
        bail!("「{name}」の引数の数が正しくありません（{expected}のところに {} 個）。", args.len());
    }
    Ok(())
}

pub(crate) fn array(args: &[Value], k: usize) -> Result<&Array> {
    args[k].array()
}

pub(crate) fn one(value: impl Into<Value>) -> Result<Vec<Value>> {
    Ok(vec![value.into()])
}

pub(crate) fn none() -> Result<Vec<Value>> {
    Ok(Vec::new())
}

/// 数値の引数（コマンド形式の '2' のような文字も数値として読む）
pub(crate) fn number(a: &Array, what: &str) -> Result<f64> {
    if a.class == Class::Char {
        let text = a.to_text();
        return text.trim().parse().or_else(|_| bail!("{what}には数値を指定してください（「{text}」）。"));
    }
    if a.numel() != 1 {
        bail!("{what}にはスカラーを指定してください（{} の値があります）。", a.size_text());
    }
    Ok(a.data[0])
}

/// 0 以上の整数の引数（負の数は 0 とみなす）
pub(crate) fn count(a: &Array, what: &str) -> Result<usize> {
    let v = number(a, what)?;
    if v.fract() != 0.0 || v.is_nan() {
        bail!("{what}は整数にしてください（{}）。", fmt_g(v, 5));
    }
    Ok(v.max(0.0) as usize)
}

pub(crate) fn text(value: &Value, what: &str) -> Result<String> {
    match value {
        Value::Array(a) if a.class == Class::Char || a.is_empty() => Ok(a.to_text()),
        _ => bail!("{what}は文字列にしてください。"),
    }
}

pub(crate) fn texts(name: &str, args: &[Value]) -> Result<Vec<String>> {
    args.iter().map(|a| text(a, &format!("「{name}」の引数"))).collect()
}

pub(crate) fn is_text(value: &Value) -> bool {
    matches!(value, Value::Array(a) if a.class == Class::Char)
}

/// zeros(n)、zeros(r, c)、zeros([r c]) の大きさ。後ろの 'double' などの型の名前は無視する
pub(crate) fn dims(name: &str, args: &[Value]) -> Result<(usize, usize)> {
    let args: Vec<&Array> = args
        .iter()
        .filter(|v| !is_text(v))
        .map(|v| v.array())
        .collect::<Result<_>>()?;
    let what = format!("「{name}」の大きさ");
    match args.as_slice() {
        [] => Ok((1, 1)),
        [a] if a.numel() == 2 => Ok((count(&Array::scalar(a.data[0]), &what)?, count(&Array::scalar(a.data[1]), &what)?)),
        [a] => {
            let n = count(a, &what)?;
            Ok((n, n))
        }
        [r, c] => Ok((count(r, &what)?, count(c, &what)?)),
        _ => bail!("「{name}」の大きさは 2 次元までにしてください。"),
    }
}

/// 集計する次元。指定がなければ、大きさが 1 でない最初の次元
pub(crate) fn dim_arg(name: &str, a: &Array, dim: Option<&Value>) -> Result<usize> {
    match dim {
        Some(d) => match count(d.array()?, &format!("{name} の次元"))? {
            d @ (1 | 2) => Ok(d),
            d => bail!("{name} の次元は 1 か 2 にしてください（{d}）。"),
        },
        None => Ok(if a.rows != 1 { 1 } else { 2 }),
    }
}

/// 次元に沿って、各列（dim = 1）か各行（dim = 2）の値を集める
pub(crate) fn lanes(a: &Array, dim: usize) -> Vec<Vec<f64>> {
    if dim == 1 {
        (0..a.cols).map(|c| a.data[c * a.rows..(c + 1) * a.rows].to_vec()).collect()
    } else {
        (0..a.rows).map(|r| (0..a.cols).map(|c| a.get(r, c)).collect()).collect()
    }
}

/// lanes の各列（各行）を集計した値を、1 行（1 列）の行列にする
pub(crate) fn from_lane_values(a: &Array, dim: usize, values: Vec<f64>) -> Array {
    if dim == 1 { Array::num(1, a.cols, values) } else { Array::num(a.rows, 1, values) }
}

/// lanes の各列（各行）を同じ長さの列（行）に変えたものを、元の形に戻す
pub(crate) fn from_lanes(a: &Array, dim: usize, lanes: Vec<Vec<f64>>, class: Class) -> Array {
    let mut data = vec![0.0; a.numel()];
    for (k, lane) in lanes.into_iter().enumerate() {
        for (i, x) in lane.into_iter().enumerate() {
            let (r, c) = if dim == 1 { (i, k) } else { (k, i) };
            data[c * a.rows + r] = x;
        }
    }
    Array::new(class, a.rows, a.cols, data)
}
