// 組み込み関数。名前から関数を引く表と、引数を読むための共通の部品。
// 種類ごとにファイルを分ける（core: 言語・ワークスペース、files: フォルダとファイル、matrix: 行列を作る・並べ替える、
// elementary: 初等関数、reduce: 集計、linalg: 線形代数、strings: 文字列と書式、graphics: 図）。

mod control;
mod core;
mod elementary;
mod freq;
mod files;
mod graphics;
mod help;
pub(crate) mod io;
mod linalg;
mod matrix;
mod mv;
mod numeric;
mod poly;
mod reduce;
pub(crate) mod strings;
mod time;

pub(crate) use files::resolve_path;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::value::{Array, C64, Class, Value};
use crate::tr;

/// 組み込み関数。引数と、求める出力の数（nargout）を受け取る
pub(crate) type Builtin = fn(&mut Interp, Vec<Value>, usize) -> Result<Vec<Value>>;

const TABLES: &[&[(&str, Builtin)]] = &[
    core::TABLE,
    files::TABLE,
    mv::TABLE,
    matrix::TABLE,
    elementary::TABLE,
    reduce::TABLE,
    linalg::TABLE,
    poly::TABLE,
    control::TABLE,
    freq::TABLE,
    time::TABLE,
    numeric::TABLE,
    strings::TABLE,
    io::TABLE,
    graphics::TABLE,
    help::TABLE,
];

fn table() -> &'static HashMap<&'static str, Builtin> {
    static TABLE: OnceLock<HashMap<&'static str, Builtin>> = OnceLock::new();
    TABLE.get_or_init(|| TABLES.iter().flat_map(|t| t.iter().copied()).collect())
}

pub(crate) fn lookup(name: &str) -> Option<Builtin> {
    table().get(name).copied()
}

// 複素数を正しく扱える組み込み関数。ほかの関数に複素数を渡すとエラーにする（虚部を黙って捨てないように）
const ACCEPTS_COMPLEX: &[&str] = &[
    // 表示・型・大きさ・ファイル
    "save", "writematrix", "csvwrite", "dlmwrite", "disp", "display", "class", "isa", "isequal", "isnumeric", "isfloat", "isreal", "ischar", "islogical", "isempty",
    "isscalar", "isvector", "isrow", "iscolumn", "ismatrix", "size", "numel", "length", "ndims", "feval", "num2str",
    "mat2str",
    // 制御系（複素数の根や、複素数の点での値）
    "zpk", "evalfr",
    // 行列の操作
    "reshape", "repmat", "fliplr", "flipud", "circshift", "cat", "horzcat", "vertcat", "diag", "transpose", "find", "any",
    "all", "double", "sort", "cumsum", "cumprod",
    // 初等関数
    "real", "imag", "conj", "angle", "complex", "abs", "sqrt", "exp", "log", "log10", "log2", "sin", "cos", "tan", "sinh",
    "cosh", "tanh", "asin", "acos", "atan", "power", "floor", "ceil", "round", "fix", "sign", "isnan", "isinf", "isfinite",
    // 集計
    "sum", "prod", "mean", "max", "min",
    // 線形代数
    "inv", "det", "trace", "kron", "eig", "svd", "rank", "norm", "null", "pinv", "lu", "qr", "chol", "expm",
    // 多項式
    "roots", "poly", "polyval", "conv", "deconv", "polyder", "polyint",
];

pub(crate) fn accepts_complex(name: &str) -> bool {
    ACCEPTS_COMPLEX.contains(&name)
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
        let given = args.len();
        let expected = if min == max {
            tr!("{min} 個", "{min}")
        } else if max == usize::MAX {
            tr!("{min} 個以上", "{min} or more")
        } else {
            tr!("{min}〜{max} 個", "{min} to {max}")
        };
        bail!("「{name}」の引数の数が正しくありません（{expected}のところに {given} 個）。", "Wrong number of arguments for '{name}' (expected {expected}, got {given}).");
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
        return text.trim().parse().or_else(|_| bail!("{what}には数値を指定してください（「{text}」）。", "Expected a number for {what} ('{text}')."));
    }
    if a.numel() != 1 {
        let size = a.size_text();
        bail!("{what}にはスカラーを指定してください（{size} の値があります）。", "Expected a scalar for {what} (got a {size} value).");
    }
    Ok(a.data[0])
}

/// 0 以上の整数の引数（負の数は 0 とみなす）
pub(crate) fn count(a: &Array, what: &str) -> Result<usize> {
    let v = number(a, what)?;
    if v.fract() != 0.0 || v.is_nan() {
        let v = fmt_g(v, 5);
        bail!("{what}は整数にしてください（{v}）。", "Expected an integer for {what} ({v}).");
    }
    Ok(v.max(0.0) as usize)
}

pub(crate) fn text(value: &Value, what: &str) -> Result<String> {
    match value {
        Value::Array(a) if a.class == Class::Char || a.is_empty() => Ok(a.to_text()),
        _ => bail!("{what}は文字列にしてください。", "Expected a string for {what}."),
    }
}

pub(crate) fn texts(name: &str, args: &[Value]) -> Result<Vec<String>> {
    args.iter().map(|a| text(a, &tr!("「{name}」の引数", "the arguments of '{name}'"))).collect()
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
    let what = tr!("「{name}」の大きさ", "the size in '{name}'");
    match args.as_slice() {
        [] => Ok((1, 1)),
        [a] if a.numel() == 2 => Ok((count(&Array::scalar(a.data[0]), &what)?, count(&Array::scalar(a.data[1]), &what)?)),
        [a] => {
            let n = count(a, &what)?;
            Ok((n, n))
        }
        [r, c] => Ok((count(r, &what)?, count(c, &what)?)),
        _ => bail!("「{name}」の大きさは 2 次元までにしてください。", "The size in '{name}' can have at most 2 dimensions."),
    }
}

/// 集計する次元。指定がなければ、大きさが 1 でない最初の次元
pub(crate) fn dim_arg(name: &str, a: &Array, dim: Option<&Value>) -> Result<usize> {
    match dim {
        Some(d) => match count(d.array()?, &tr!("{name} の次元", "the dimension in '{name}'"))? {
            d @ (1 | 2) => Ok(d),
            d => bail!("{name} の次元は 1 か 2 にしてください（{d}）。", "The dimension in '{name}' must be 1 or 2 ({d})."),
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

/// lanes の複素数版
pub(crate) fn lanes_c(a: &Array, dim: usize) -> Vec<Vec<C64>> {
    if dim == 1 {
        (0..a.cols).map(|c| (0..a.rows).map(|r| a.get_c(r, c)).collect()).collect()
    } else {
        (0..a.rows).map(|r| (0..a.cols).map(|c| a.get_c(r, c)).collect()).collect()
    }
}

pub(crate) fn from_lane_values_c(a: &Array, dim: usize, values: Vec<C64>) -> Array {
    if dim == 1 { Array::from_complex(1, a.cols, values) } else { Array::from_complex(a.rows, 1, values) }
}

/// lanes で集めた位置（列優先の線形の位置）を、元の形に並べ直した位置にする
pub(crate) fn lane_positions(a: &Array, dim: usize) -> Vec<Vec<usize>> {
    if dim == 1 {
        (0..a.cols).map(|c| (0..a.rows).map(|r| c * a.rows + r).collect()).collect()
    } else {
        (0..a.rows).map(|r| (0..a.cols).map(|c| c * a.rows + r).collect()).collect()
    }
}
