// 組み込み関数。フェーズ 0 では、行列を作る・調べる関数、初等関数、集計、
// ワークスペースの操作、図の命令だけを持つ（ほかはフェーズ 1 で modelab-builtins に分ける）。

use crate::ast::BinOp;
use crate::display;
use crate::error::{Result, bail};
use crate::figure::{FigureEvent, LineStyle, parse_style, series_of};
use crate::interp::Interp;
use crate::ops;
use crate::value::{Array, Class, Value};

const COMPLEX_LATER: &str = "複素数はフェーズ 1 で対応します";

/// 名前の関数を呼ぶ。そういう関数がなければ None
pub fn call(interp: &mut Interp, name: &str, args: Vec<Value>, nargout: usize) -> Option<Result<Vec<Value>>> {
    let args: Vec<Array> = args.into_iter().map(Value::into_array).collect();
    let one = |a: Array| Ok(vec![Value::from(a)]);
    let none = || Ok(Vec::new());
    let result = match name {
        // 定数
        "pi" => constant(name, &args, std::f64::consts::PI),
        "Inf" | "inf" => constant(name, &args, f64::INFINITY),
        "NaN" | "nan" => constant(name, &args, f64::NAN),
        "eps" => constant(name, &args, f64::EPSILON),
        "true" => arity(name, &args, 0, 0).and_then(|_| one(Array::logical(true))),
        "false" => arity(name, &args, 0, 0).and_then(|_| one(Array::logical(false))),

        // 行列を作る
        "zeros" => dims(name, &args).and_then(|(r, c)| one(Array::zeros(r, c))),
        "ones" => dims(name, &args).and_then(|(r, c)| one(Array::num(r, c, vec![1.0; r * c]))),
        "eye" => dims(name, &args).and_then(|(r, c)| one(eye(r, c))),
        "rand" => dims(name, &args).and_then(|(r, c)| one(Array::num(r, c, (0..r * c).map(|_| interp.rng.uniform()).collect()))),
        "linspace" => linspace(&args).and_then(one),

        // 大きさ・型
        "size" => size(&args, nargout).map(|v| v.into_iter().map(Value::from).collect()),
        "numel" => first(name, &args, 1, 1).and_then(|a| one(Array::scalar(a.numel() as f64))),
        "length" => first(name, &args, 1, 1).and_then(|a| {
            one(Array::scalar(if a.is_empty() { 0.0 } else { a.rows.max(a.cols) as f64 }))
        }),
        "isempty" => first(name, &args, 1, 1).and_then(|a| one(Array::logical(a.is_empty()))),
        "class" => first(name, &args, 1, 1).and_then(|a| one(Array::text(a.class.name()))),

        // 初等関数
        "sin" => map(name, &args, f64::sin, None),
        "cos" => map(name, &args, f64::cos, None),
        "tan" => map(name, &args, f64::tan, None),
        "asin" => map(name, &args, f64::asin, Some(|x| (-1.0..=1.0).contains(&x))),
        "acos" => map(name, &args, f64::acos, Some(|x| (-1.0..=1.0).contains(&x))),
        "atan" => map(name, &args, f64::atan, None),
        "sinh" => map(name, &args, f64::sinh, None),
        "cosh" => map(name, &args, f64::cosh, None),
        "tanh" => map(name, &args, f64::tanh, None),
        "exp" => map(name, &args, f64::exp, None),
        "log" => map(name, &args, f64::ln, Some(|x| x >= 0.0)),
        "log10" => map(name, &args, f64::log10, Some(|x| x >= 0.0)),
        "log2" => map(name, &args, f64::log2, Some(|x| x >= 0.0)),
        "sqrt" => map(name, &args, f64::sqrt, Some(|x| x >= 0.0)),
        "abs" => map(name, &args, f64::abs, None),
        "floor" => map(name, &args, f64::floor, None),
        "ceil" => map(name, &args, f64::ceil, None),
        "round" => map(name, &args, f64::round, None),
        "fix" => map(name, &args, f64::trunc, None),
        "sign" => map(name, &args, |x| if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { x }, None),
        "atan2" => map2(name, &args, f64::atan2),
        "mod" => map2(name, &args, |x, y| if y == 0.0 { x } else { x - (x / y).floor() * y }),
        "rem" => map2(name, &args, |x, y| x - (x / y).trunc() * y),

        // 集計
        "sum" => reduce(name, &args, 0.0, |acc, x| acc + x).and_then(one),
        "prod" => reduce(name, &args, 1.0, |acc, x| acc * x).and_then(one),
        "mean" => mean(&args).and_then(one),
        "max" => extremum(name, &args, nargout, |x, best| x > best),
        "min" => extremum(name, &args, nargout, |x, best| x < best),

        // 線形代数
        "inv" => first(name, &args, 1, 1).and_then(|a| {
            let mut warnings = Vec::new();
            let result = ops::inverse(&a, &mut warnings);
            warnings.into_iter().for_each(|w| interp.warn(w));
            one(result?)
        }),
        "det" => first(name, &args, 1, 1).and_then(|a| {
            if !a.is_square() {
                bail!("行列式は正方行列にだけ求められます（{}）。", a.size_text());
            }
            one(Array::scalar(ops::lu(&a).det()))
        }),
        "trace" => first(name, &args, 1, 1).and_then(|a| {
            if !a.is_square() {
                bail!("トレースは正方行列にだけ求められます（{}）。", a.size_text());
            }
            one(Array::scalar((0..a.rows).map(|i| a.get(i, i)).sum()))
        }),

        // 表示・ワークスペース
        "disp" => first(name, &args, 1, 1).and_then(|a| {
            let text = display::disp(&a.into(), interp.format);
            interp.print(text);
            none()
        }),
        "clc" => arity(name, &args, 0, 0).and_then(|_| {
            interp.clear_output();
            interp.clear_console = true;
            none()
        }),
        "clear" => texts(name, &args).and_then(|names| {
            let names: Vec<String> = names.into_iter().filter(|n| n != "all" && n != "variables").collect();
            interp.clear_vars(&names);
            none()
        }),
        "who" => arity(name, &args, 0, 0).and_then(|_| {
            let names = interp.var_names();
            if !names.is_empty() {
                interp.print(format!("変数:\n\n{}\n\n", names.join("  ")));
            }
            none()
        }),
        "format" => texts(name, &args).and_then(|options| {
            if options.is_empty() {
                interp.format = Default::default();
            }
            for option in options {
                match option.to_lowercase().as_str() {
                    "short" => interp.format.long = false,
                    "long" => interp.format.long = true,
                    "compact" => interp.format.compact = true,
                    "loose" => interp.format.compact = false,
                    _ => bail!("format の「{option}」は使えません（short、long、compact、loose）。"),
                }
            }
            none()
        }),

        // 図
        "plot" => plot(interp, args).and_then(|_| none()),
        "figure" => figure(interp, &args).map(|id| if nargout > 0 { vec![Array::scalar(f64::from(id)).into()] } else { Vec::new() }),
        "hold" => hold(interp, &args).and_then(|_| none()),
        "title" | "xlabel" | "ylabel" => label(interp, name, &args).and_then(|_| none()),
        "close" => close(interp, &args).and_then(|_| none()),
        _ => return None,
    };
    Some(result)
}

fn arity(name: &str, args: &[Array], min: usize, max: usize) -> Result<()> {
    if args.len() < min || args.len() > max {
        let expected = if min == max { format!("{min} 個") } else { format!("{min}〜{max} 個") };
        bail!("「{name}」の引数の数が正しくありません（{expected}のところに {} 個）。", args.len());
    }
    Ok(())
}

fn first(name: &str, args: &[Array], min: usize, max: usize) -> Result<Array> {
    arity(name, args, min, max)?;
    Ok(args[0].clone())
}

fn constant(name: &str, args: &[Array], v: f64) -> Result<Vec<Value>> {
    let (r, c) = dims(name, args)?;
    Ok(vec![Array::num(r, c, vec![v; r * c]).into()])
}

/// 数値の引数（コマンド形式の '2' のような文字も数値として読む）
fn number(a: &Array, what: &str) -> Result<f64> {
    if a.class == Class::Char {
        let text = a.to_text();
        return text.trim().parse().or_else(|_| bail!("{what}には数値を指定してください（「{text}」）。"));
    }
    if a.numel() != 1 {
        bail!("{what}にはスカラーを指定してください（{} の値があります）。", a.size_text());
    }
    Ok(a.data[0])
}

fn count(a: &Array, what: &str) -> Result<usize> {
    let v = number(a, what)?;
    if v.fract() != 0.0 || v.is_nan() {
        bail!("{what}は整数にしてください（{}）。", display::fmt_g(v, 5));
    }
    Ok(v.max(0.0) as usize)
}

fn texts(name: &str, args: &[Array]) -> Result<Vec<String>> {
    args.iter()
        .map(|a| if a.class == Class::Char { Ok(a.to_text()) } else { bail!("「{name}」の引数は文字列にしてください。") })
        .collect()
}

/// zeros(n)、zeros(r, c)、zeros([r c]) の大きさ
fn dims(name: &str, args: &[Array]) -> Result<(usize, usize)> {
    let what = format!("「{name}」の大きさ");
    match args {
        [] => Ok((1, 1)),
        [a] if a.numel() == 2 && a.class != Class::Char => {
            Ok((count(&Array::scalar(a.data[0]), &what)?, count(&Array::scalar(a.data[1]), &what)?))
        }
        [a] => {
            let n = count(a, &what)?;
            Ok((n, n))
        }
        [r, c] => Ok((count(r, &what)?, count(c, &what)?)),
        _ => bail!("「{name}」の大きさは 2 次元までにしてください。"),
    }
}

fn eye(rows: usize, cols: usize) -> Array {
    let mut m = Array::zeros(rows, cols);
    for i in 0..rows.min(cols) {
        m.data[i * rows + i] = 1.0;
    }
    m
}

fn linspace(args: &[Array]) -> Result<Array> {
    arity("linspace", args, 2, 3)?;
    let a = number(&args[0], "linspace の始め")?;
    let b = number(&args[1], "linspace の終わり")?;
    let n = match args.get(2) {
        Some(n) => count(n, "linspace の点の数")?,
        None => 100,
    };
    let data = match n {
        0 => Vec::new(),
        1 => vec![b],
        _ => (0..n).map(|k| if k == n - 1 { b } else { a + (b - a) * k as f64 / (n - 1) as f64 }).collect(),
    };
    Ok(Array::row(data))
}

fn size(args: &[Array], nargout: usize) -> Result<Vec<Array>> {
    arity("size", args, 1, 2)?;
    let a = &args[0];
    let dims = [a.rows, a.cols];
    if let Some(d) = args.get(1) {
        let d = count(d, "size の次元")?;
        if d == 0 {
            bail!("size の次元は 1 以上にしてください。");
        }
        return Ok(vec![Array::scalar(dims.get(d - 1).copied().unwrap_or(1) as f64)]);
    }
    if nargout <= 1 {
        return Ok(vec![Array::row(dims.iter().map(|&n| n as f64).collect())]);
    }
    Ok((0..nargout).map(|k| Array::scalar(dims.get(k).copied().unwrap_or(1) as f64)).collect())
}

fn map(name: &str, args: &[Array], f: fn(f64) -> f64, domain: Option<fn(f64) -> bool>) -> Result<Vec<Value>> {
    let a = first(name, args, 1, 1)?;
    if let Some(ok) = domain
        && let Some(x) = a.data.iter().find(|&&x| !x.is_nan() && !ok(x))
    {
        bail!("{name}({}) は複素数になります。{COMPLEX_LATER}。", display::fmt_g(*x, 5));
    }
    Ok(vec![Array::num(a.rows, a.cols, a.data.iter().map(|&x| f(x)).collect()).into()])
}

fn map2(name: &str, args: &[Array], f: fn(f64, f64) -> f64) -> Result<Vec<Value>> {
    arity(name, args, 2, 2)?;
    // 大きさのエラーの文面は、演算子の代わりに関数名で出す
    let result = ops::elementwise(BinOp::ElemMul, &args[0], &args[1], Class::Double, |x, y| Ok(f(x, y)));
    match result {
        Ok(a) => Ok(vec![a.into()]),
        Err(_) => bail!("「{name}」の引数の大きさが合いません（{} と {}）。", args[0].size_text(), args[1].size_text()),
    }
}

// 集計する次元。指定がなければ、大きさが 1 でない最初の次元
fn reduce_dim(name: &str, a: &Array, dim: Option<&Array>) -> Result<usize> {
    match dim {
        Some(d) => match count(d, &format!("{name} の次元"))? {
            d @ (1 | 2) => Ok(d),
            d => bail!("{name} の次元は 1 か 2 にしてください（{d}）。"),
        },
        None => Ok(if a.rows != 1 { 1 } else { 2 }),
    }
}

// 次元に沿って各列（dim = 1）か各行（dim = 2）の値を集める
fn lanes(a: &Array, dim: usize) -> Vec<Vec<f64>> {
    if dim == 1 {
        (0..a.cols).map(|c| (0..a.rows).map(|r| a.get(r, c)).collect()).collect()
    } else {
        (0..a.rows).map(|r| (0..a.cols).map(|c| a.get(r, c)).collect()).collect()
    }
}

fn shape_of_lanes(a: &Array, dim: usize, values: Vec<f64>) -> Array {
    if dim == 1 { Array::num(1, a.cols, values) } else { Array::num(a.rows, 1, values) }
}

fn reduce(name: &str, args: &[Array], init: f64, f: fn(f64, f64) -> f64) -> Result<Array> {
    arity(name, args, 1, 2)?;
    let a = &args[0];
    if a.rows == 0 && a.cols == 0 && args.len() == 1 {
        return Ok(Array::scalar(init));
    }
    let dim = reduce_dim(name, a, args.get(1))?;
    let values = lanes(a, dim).into_iter().map(|lane| lane.into_iter().fold(init, f)).collect();
    Ok(shape_of_lanes(a, dim, values))
}

fn mean(args: &[Array]) -> Result<Array> {
    arity("mean", args, 1, 2)?;
    let a = &args[0];
    if a.is_empty() && args.len() == 1 {
        return Ok(Array::scalar(f64::NAN));
    }
    let dim = reduce_dim("mean", a, args.get(1))?;
    let values = lanes(a, dim).into_iter().map(|lane| lane.iter().sum::<f64>() / lane.len() as f64).collect();
    Ok(shape_of_lanes(a, dim, values))
}

// max / min。NaN は無視する。max(A, B) は要素ごと、max(A, [], dim) は次元を指定
fn extremum(name: &str, args: &[Array], nargout: usize, better: fn(f64, f64) -> bool) -> Result<Vec<Value>> {
    arity(name, args, 1, 3)?;
    if args.len() == 2 {
        let pick = |x: f64, y: f64| if y.is_nan() || better(x, y) { x } else { y };
        let a = ops::elementwise(BinOp::ElemMul, &args[0], &args[1], Class::Double, |x, y| Ok(pick(x, y)));
        return match a {
            Ok(a) => Ok(vec![a.into()]),
            Err(_) => bail!("「{name}」の引数の大きさが合いません（{} と {}）。", args[0].size_text(), args[1].size_text()),
        };
    }
    let a = &args[0];
    if args.len() == 3 && !args[1].is_empty() {
        bail!("{name}(A, [], dim) の 2 番目の引数は [] にしてください。");
    }
    if a.is_empty() {
        return Ok(vec![Array::empty().into(), Array::empty().into()]);
    }
    let dim = reduce_dim(name, a, args.get(2))?;
    let (values, indices): (Vec<f64>, Vec<f64>) = lanes(a, dim)
        .into_iter()
        .map(|lane| {
            let mut best: Option<(f64, usize)> = None;
            for (i, &x) in lane.iter().enumerate() {
                if !x.is_nan() && best.is_none_or(|(b, _)| better(x, b)) {
                    best = Some((x, i));
                }
            }
            best.map_or((f64::NAN, 1.0), |(x, i)| (x, (i + 1) as f64))
        })
        .unzip();
    let mut out = vec![shape_of_lanes(a, dim, values).into()];
    if nargout >= 2 {
        out.push(shape_of_lanes(a, dim, indices).into());
    }
    Ok(out)
}

fn plot(interp: &mut Interp, args: Vec<Array>) -> Result<()> {
    if args.is_empty() {
        bail!("plot にはデータを渡してください（plot(y)、plot(x, y) など）。");
    }
    let mut series = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i].class == Class::Char {
            bail!("plot の {} 番目の引数は数値にしてください。", i + 1);
        }
        let (x, y) = if args.get(i + 1).is_some_and(|a| a.class != Class::Char) {
            i += 2;
            (Some(&args[i - 2]), &args[i - 1])
        } else {
            i += 1;
            (None, &args[i - 1])
        };
        let style = match args.get(i) {
            Some(s) if s.class == Class::Char => {
                i += 1;
                parse_style(&s.to_text())?
            }
            _ => LineStyle::default(),
        };
        series.extend(series_of(x, y, &style)?);
    }
    let figure = interp.figures.current();
    if !figure.hold {
        figure.series.clear();
        figure.title.clear();
        figure.xlabel.clear();
        figure.ylabel.clear();
    }
    figure.series.extend(series);
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    Ok(())
}

fn figure(interp: &mut Interp, args: &[Array]) -> Result<u32> {
    arity("figure", args, 0, 1)?;
    let id = match args.first() {
        Some(a) => {
            let n = count(a, "図の番号")?;
            if n == 0 || n > u32::MAX as usize {
                bail!("図の番号は 1 以上の整数にしてください。");
            }
            n as u32
        }
        None => interp.figures.next_id(),
    };
    interp.figures.select(id);
    interp.figure_events.push(FigureEvent::Updated { id });
    Ok(id)
}

fn hold(interp: &mut Interp, args: &[Array]) -> Result<()> {
    let options = texts("hold", args)?;
    let figure = interp.figures.current();
    figure.hold = match options.first().map(|s| s.to_lowercase()).as_deref() {
        None => !figure.hold,
        Some("on") => true,
        Some("off") => false,
        Some(other) => bail!("hold の「{other}」は使えません（on か off）。"),
    };
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    Ok(())
}

fn label(interp: &mut Interp, name: &str, args: &[Array]) -> Result<()> {
    let text = match texts(name, args)?.as_slice() {
        [text] => text.clone(),
        _ => bail!("「{name}」には文字列を 1 つ渡してください。"),
    };
    let figure = interp.figures.current();
    match name {
        "title" => figure.title = text,
        "xlabel" => figure.xlabel = text,
        _ => figure.ylabel = text,
    }
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    Ok(())
}

fn close(interp: &mut Interp, args: &[Array]) -> Result<()> {
    arity("close", args, 0, 1)?;
    let ids = match args.first() {
        Some(a) if a.class == Class::Char && a.to_text() == "all" => interp.figures.ids(),
        Some(a) => vec![count(a, "図の番号")? as u32],
        None => interp.figures.current_id().into_iter().collect(),
    };
    for id in ids {
        if interp.figures.close(id) {
            interp.figure_events.push(FigureEvent::Closed { id });
        }
    }
    Ok(())
}
