// 初等関数（要素ごとに計算する関数）。実数の入力で結果が実数に収まるときは実数で計算し、
// 定義域の外（sqrt(-1)、log(-1) など）や複素数の入力では複素数で計算する。

use super::{Builtin, arity, array, one};
use crate::ast::BinOp;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::ops;
use crate::value::{Array, C64, Class, Value};

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("real", real),
    ("imag", imag),
    ("conj", conj),
    ("angle", angle),
    ("complex", complex),
    ("abs", abs),
    ("sqrt", sqrt),
    ("exp", exp),
    ("log", log),
    ("log10", log10),
    ("log2", log2),
    ("sin", sin),
    ("cos", cos),
    ("tan", tan),
    ("sinh", sinh),
    ("cosh", cosh),
    ("tanh", tanh),
    ("asin", asin),
    ("acos", acos),
    ("atan", atan),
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

/// 要素ごとの関数。domain の外の実数や複素数の入力は、complex の関数で計算する
fn map(
    name: &str,
    args: &[Value],
    real: fn(f64) -> f64,
    complex: fn(C64) -> C64,
    domain: Option<fn(f64) -> bool>,
) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    let in_domain = domain.is_none_or(|ok| a.data.iter().all(|&x| x.is_nan() || ok(x)));
    if !a.is_complex() && in_domain {
        return one(Array::num(a.rows, a.cols, a.data.iter().map(|&x| real(x)).collect()));
    }
    one(Array::from_complex(a.rows, a.cols, a.complex_values().into_iter().map(complex)))
}

fn map2(name: &str, args: &[Value], f: fn(f64, f64) -> f64) -> Result<Vec<Value>> {
    arity(name, args, 2, 2)?;
    let (a, b) = (array(args, 0)?, array(args, 1)?);
    match ops::elementwise(BinOp::ElemMul, a, b, Class::Double, |x, y| Ok(f(x, y))) {
        Ok(result) => one(result),
        Err(_) => bail!("「{name}」の引数の大きさが合いません（{} と {}）。", "The sizes of the arguments of '{name}' do not match ({} and {}).", a.size_text(), b.size_text()),
    }
}

// 実部と虚部のそれぞれに f を使う（floor など）
fn map_parts(name: &str, args: &[Value], f: fn(f64) -> f64) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    let mut r = Array::num(a.rows, a.cols, a.data.iter().map(|&x| f(x)).collect());
    r.imag = a.imag.as_ref().map(|im| im.iter().map(|&x| f(x)).collect());
    one(r.simplify())
}

fn to_real(name: &str, args: &[Value], f: fn(C64) -> f64) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    one(Array::num(a.rows, a.cols, a.complex_values().into_iter().map(f).collect()))
}

fn test(name: &str, args: &[Value], f: fn(C64) -> bool) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    let data = a.complex_values().into_iter().map(|z| if f(z) { 1.0 } else { 0.0 }).collect();
    one(Array::new(Class::Logical, a.rows, a.cols, data))
}

fn real(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    to_real("real", &args, |z| z.re)
}

fn imag(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    to_real("imag", &args, |z| z.im)
}

fn angle(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    to_real("angle", &args, |z| z.im.atan2(z.re))
}

fn abs(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    to_real("abs", &args, |z| if z.im == 0.0 { z.re.abs() } else { z.norm() })
}

fn conj(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("conj", &args, 1, 1)?;
    let a = array(&args, 0)?;
    let mut r = a.clone();
    if let Some(im) = &mut r.imag {
        im.iter_mut().for_each(|x| *x = -*x);
    }
    one(r)
}

// complex(a, b) = a + b·i
fn complex(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("complex", &args, 1, 2)?;
    let a = array(&args, 0)?;
    let Some(b) = args.get(1) else { return one(a.clone().with_class(Class::Double)) };
    let b = b.array()?;
    let re = ops::elementwise(BinOp::Add, a, b, Class::Double, |x, _| Ok(x))?;
    let im = ops::elementwise(BinOp::Add, a, b, Class::Double, |_, y| Ok(y))?;
    one(Array::complex(re.rows, re.cols, re.data, im.data))
}

macro_rules! complex_aware {
    ($name:ident, $real:expr, $complex:expr) => {
        complex_aware!($name, $real, $complex, None);
    };
    ($name:ident, $real:expr, $complex:expr, $domain:expr) => {
        fn $name(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
            map(stringify!($name), &args, $real, $complex, $domain)
        }
    };
}

complex_aware!(sqrt, f64::sqrt, |z: C64| z.sqrt(), Some(|x| x >= 0.0));
complex_aware!(exp, f64::exp, |z: C64| z.exp());
complex_aware!(log, f64::ln, |z: C64| z.ln(), Some(|x| x >= 0.0));
complex_aware!(log10, f64::log10, |z: C64| z.ln() / std::f64::consts::LN_10, Some(|x| x >= 0.0));
complex_aware!(log2, f64::log2, |z: C64| z.ln() / std::f64::consts::LN_2, Some(|x| x >= 0.0));
complex_aware!(sin, f64::sin, |z: C64| z.sin());
complex_aware!(cos, f64::cos, |z: C64| z.cos());
complex_aware!(tan, f64::tan, |z: C64| z.tan());
complex_aware!(sinh, f64::sinh, |z: C64| z.sinh());
complex_aware!(cosh, f64::cosh, |z: C64| z.cosh());
complex_aware!(tanh, f64::tanh, |z: C64| z.tanh());
complex_aware!(atan, f64::atan, |z: C64| z.atan());
complex_aware!(asin, f64::asin, asin_c, Some(|x| (-1.0..=1.0).contains(&x)));
complex_aware!(acos, f64::acos, acos_c, Some(|x| (-1.0..=1.0).contains(&x)));

// |x| > 1 の実数の asin・acos は、MATLAB と同じ側の値にする（asin(2) = π/2 − 1.3170i、acos(2) = 1.3170i）
fn asin_c(z: C64) -> C64 {
    if z.im == 0.0 && z.re.abs() > 1.0 {
        let x = z.re;
        return C64::new(x.signum() * std::f64::consts::FRAC_PI_2, -x.signum() * x.abs().acosh());
    }
    z.asin()
}

fn acos_c(z: C64) -> C64 {
    if z.im == 0.0 && z.re.abs() > 1.0 {
        let x = z.re;
        return if x > 0.0 { C64::new(0.0, x.acosh()) } else { C64::new(std::f64::consts::PI, -x.abs().acosh()) };
    }
    z.acos()
}

fn floor(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map_parts("floor", &args, f64::floor)
}

fn ceil(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map_parts("ceil", &args, f64::ceil)
}

fn round(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map_parts("round", &args, f64::round)
}

fn fix(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map_parts("fix", &args, f64::trunc)
}

// 実数は −1・0・1、複素数は z/|z|
fn sign(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let real_sign = |x: f64| {
        if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            x
        }
    };
    map("sign", &args, real_sign, |z| if z.norm() == 0.0 { z } else { z / z.norm() }, None)
}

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
    test("isnan", &args, |z| z.re.is_nan() || z.im.is_nan())
}

fn isinf(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    test("isinf", &args, |z| z.re.is_infinite() || z.im.is_infinite())
}

fn isfinite(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    test("isfinite", &args, |z| z.re.is_finite() && z.im.is_finite())
}
