// 集計（sum、mean、max など）。次元を指定しなければ、大きさが 1 でない最初の次元に沿って集計する。

use super::{Builtin, array, arity, dim_arg, from_lane_values, from_lane_values_c, lanes, lanes_c, one};
use crate::ast::BinOp;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::ops;
use crate::value::{Array, C64, Class, Value};

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("sum", sum),
    ("prod", prod),
    ("mean", mean),
    ("median", median),
    ("std", std),
    ("var", var),
    ("max", max),
    ("min", min),
];

fn reduce(name: &str, args: &[Value], empty: f64, f: impl Fn(&[f64]) -> f64) -> Result<Vec<Value>> {
    reduce_c(name, args, empty, f, None)
}

// complex があれば、複素数の行列は複素数で集計する
fn reduce_c(
    name: &str,
    args: &[Value],
    empty: f64,
    f: impl Fn(&[f64]) -> f64,
    complex: Option<fn(&[C64]) -> C64>,
) -> Result<Vec<Value>> {
    arity(name, args, 1, 2)?;
    let a = array(args, 0)?;
    if a.rows == 0 && a.cols == 0 && args.len() == 1 {
        return one(Array::scalar(empty));
    }
    let dim = dim_arg(name, a, args.get(1))?;
    if let Some(g) = complex
        && a.is_complex()
    {
        let values = lanes_c(a, dim).iter().map(|lane| g(lane)).collect();
        return one(from_lane_values_c(a, dim, values));
    }
    let values = lanes(a, dim).iter().map(|lane| f(lane)).collect();
    one(from_lane_values(a, dim, values))
}

fn sum(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    reduce_c("sum", &args, 0.0, |v| v.iter().sum(), Some(|v| v.iter().sum()))
}

fn prod(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    reduce_c("prod", &args, 1.0, |v| v.iter().product(), Some(|v| v.iter().product()))
}

fn mean_of(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn mean(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    reduce_c("mean", &args, f64::NAN, mean_of, Some(|v| v.iter().sum::<C64>() / v.len() as f64))
}

fn median(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    reduce("median", &args, f64::NAN, |v| {
        if v.is_empty() || v.iter().any(|x| x.is_nan()) {
            return f64::NAN;
        }
        let mut sorted = v.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).expect("NaN は除いてある"));
        let n = sorted.len();
        if n % 2 == 1 { sorted[n / 2] } else { (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0 }
    })
}

// 分散。weight 0 は n − 1 で割る（標本の不偏分散）、1 は n で割る
fn variance(v: &[f64], weight: f64) -> f64 {
    let n = v.len() as f64;
    if v.len() == 1 {
        return 0.0;
    }
    let m = mean_of(v);
    let ss: f64 = v.iter().map(|x| (x - m) * (x - m)).sum();
    ss / if weight == 1.0 { n } else { n - 1.0 }
}

fn spread(name: &str, args: &[Value], root: bool) -> Result<Vec<Value>> {
    arity(name, args, 1, 3)?;
    let weight = match args.get(1) {
        Some(w) if !w.array()?.is_empty() => w.array()?.data[0],
        _ => 0.0,
    };
    if weight != 0.0 && weight != 1.0 {
        bail!("{name} の重みは 0 か 1 にしてください。", "The weight in {name} must be 0 or 1.");
    }
    let rest: Vec<Value> = std::iter::once(args[0].clone()).chain(args.get(2).cloned()).collect();
    reduce(name, &rest, f64::NAN, |v| {
        let var = variance(v, weight);
        if root { var.sqrt() } else { var }
    })
}

fn std(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    spread("std", &args, true)
}

fn var(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    spread("var", &args, false)
}

// max / min。NaN は無視する。max(A, B) は要素ごと、max(A, [], dim) は次元を指定、[m, i] = max(…) で位置も返す
fn extremum(name: &str, args: &[Value], nargout: usize, better: fn(f64, f64) -> bool) -> Result<Vec<Value>> {
    arity(name, args, 1, 3)?;
    // 複素数は絶対値で比べ、同じなら偏角で比べる（MATLAB と同じ）
    let key = |z: C64, complex: bool| if complex { (z.norm(), z.arg()) } else { (z.re, 0.0) };
    let wins = |x: (f64, f64), y: (f64, f64)| better(x.0, y.0) || (x.0 == y.0 && better(x.1, y.1));
    if args.len() == 2 {
        let (a, b) = (array(args, 0)?, array(args, 1)?);
        let complex = a.is_complex() || b.is_complex();
        let pick = |x: C64, y: C64| {
            let (kx, ky) = (key(x, complex), key(y, complex));
            if ky.0.is_nan() || wins(kx, ky) || (kx == ky) { x } else { y }
        };
        return match ops::elementwise_c(BinOp::ElemMul, a, b, pick) {
            Ok(result) => one(result),
            Err(_) => bail!("「{name}」の引数の大きさが合いません（{} と {}）。", "The sizes of the arguments of '{name}' do not match ({} and {}).", a.size_text(), b.size_text()),
        };
    }
    let a = array(args, 0)?;
    if args.len() == 3 && !array(args, 1)?.is_empty() {
        bail!("{name}(A, [], dim) の 2 番目の引数は [] にしてください。", "The 2nd argument of {name}(A, [], dim) must be [].");
    }
    if a.is_empty() {
        return Ok(vec![Array::empty().into(), Array::empty().into()]);
    }
    let dim = dim_arg(name, a, args.get(2))?;
    let complex = a.is_complex();
    let (values, indices): (Vec<C64>, Vec<f64>) = lanes_c(a, dim)
        .into_iter()
        .map(|lane| {
            let mut best: Option<(C64, usize)> = None;
            for (i, &z) in lane.iter().enumerate() {
                let k = key(z, complex);
                if !k.0.is_nan() && best.is_none_or(|(b, _)| wins(k, key(b, complex))) {
                    best = Some((z, i));
                }
            }
            best.map_or((C64::new(f64::NAN, 0.0), 1.0), |(z, i)| (z, (i + 1) as f64))
        })
        .unzip();
    let class = if a.class == Class::Logical { Class::Logical } else { Class::Double };
    let mut out = vec![from_lane_values_c(a, dim, values).with_class(class).into()];
    if nargout >= 2 {
        out.push(from_lane_values(a, dim, indices).into());
    }
    Ok(out)
}

fn max(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    extremum("max", &args, nargout, |x, best| x > best)
}

fn min(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    extremum("min", &args, nargout, |x, best| x < best)
}
