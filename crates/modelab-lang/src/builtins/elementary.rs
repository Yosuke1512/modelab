// 初等関数（要素ごとに計算する関数）。

use super::{Builtin, arity, array, one};
use crate::ast::BinOp;
use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::ops;
use crate::value::{Array, Class, Value};

const COMPLEX_LATER: &str = "複素数は段階 2 で対応します";

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("sin", sin),
    ("cos", cos),
    ("tan", tan),
    ("asin", asin),
    ("acos", acos),
    ("atan", atan),
    ("sinh", sinh),
    ("cosh", cosh),
    ("tanh", tanh),
    ("exp", exp),
    ("log", log),
    ("log10", log10),
    ("log2", log2),
    ("sqrt", sqrt),
    ("abs", abs),
    ("floor", floor),
    ("ceil", ceil),
    ("round", round),
    ("fix", fix),
    ("sign", sign),
    ("atan2", atan2),
    ("hypot", hypot),
    ("mod", mod_),
    ("rem", rem),
    ("power", power),
    ("isnan", isnan),
    ("isinf", isinf),
    ("isfinite", isfinite),
];

fn map(name: &str, args: &[Value], f: fn(f64) -> f64, domain: Option<fn(f64) -> bool>) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    if let Some(ok) = domain
        && let Some(x) = a.data.iter().find(|&&x| !x.is_nan() && !ok(x))
    {
        bail!("{name}({}) は複素数になります。{COMPLEX_LATER}。", fmt_g(*x, 5));
    }
    one(Array::num(a.rows, a.cols, a.data.iter().map(|&x| f(x)).collect()))
}

fn map2(name: &str, args: &[Value], f: fn(f64, f64) -> f64) -> Result<Vec<Value>> {
    arity(name, args, 2, 2)?;
    let (a, b) = (array(args, 0)?, array(args, 1)?);
    match ops::elementwise(BinOp::ElemMul, a, b, Class::Double, |x, y| Ok(f(x, y))) {
        Ok(result) => one(result),
        Err(_) => bail!("「{name}」の引数の大きさが合いません（{} と {}）。", a.size_text(), b.size_text()),
    }
}

fn test(name: &str, args: &[Value], f: fn(f64) -> bool) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    one(Array::new(Class::Logical, a.rows, a.cols, a.data.iter().map(|&x| if f(x) { 1.0 } else { 0.0 }).collect()))
}

macro_rules! unary {
    ($name:ident, $f:expr) => {
        unary!($name, $f, None);
    };
    ($name:ident, $f:expr, $domain:expr) => {
        fn $name(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
            map(stringify!($name), &args, $f, $domain)
        }
    };
}

unary!(sin, f64::sin);
unary!(cos, f64::cos);
unary!(tan, f64::tan);
unary!(asin, f64::asin, Some(|x| (-1.0..=1.0).contains(&x)));
unary!(acos, f64::acos, Some(|x| (-1.0..=1.0).contains(&x)));
unary!(atan, f64::atan);
unary!(sinh, f64::sinh);
unary!(cosh, f64::cosh);
unary!(tanh, f64::tanh);
unary!(exp, f64::exp);
unary!(log, f64::ln, Some(|x| x >= 0.0));
unary!(log10, f64::log10, Some(|x| x >= 0.0));
unary!(log2, f64::log2, Some(|x| x >= 0.0));
unary!(sqrt, f64::sqrt, Some(|x| x >= 0.0));
unary!(abs, f64::abs);
unary!(floor, f64::floor);
unary!(ceil, f64::ceil);
unary!(round, f64::round);
unary!(fix, f64::trunc);
unary!(sign, |x| if x > 0.0 {
    1.0
} else if x < 0.0 {
    -1.0
} else {
    x
});

fn atan2(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map2("atan2", &args, f64::atan2)
}

fn hypot(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map2("hypot", &args, f64::hypot)
}

fn mod_(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map2("mod", &args, |x, y| if y == 0.0 { x } else { x - (x / y).floor() * y })
}

fn rem(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map2("rem", &args, |x, y| x - (x / y).trunc() * y)
}

fn power(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("power", &args, 2, 2)?;
    one(ops::binary(BinOp::ElemPow, array(&args, 0)?, array(&args, 1)?, &mut Vec::new())?)
}

fn isnan(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    test("isnan", &args, f64::is_nan)
}

fn isinf(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    test("isinf", &args, f64::is_infinite)
}

fn isfinite(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    test("isfinite", &args, f64::is_finite)
}
