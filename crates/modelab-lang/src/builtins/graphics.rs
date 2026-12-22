// 図の組み込み関数（plot、figure、hold、title など）。描くのは画面側で、ここでは図のデータを変えて知らせるだけ。

use super::{Builtin, arity, count, is_text, none, one, text, texts};
use crate::error::{Result, bail};
use crate::figure::{FigureEvent, LineStyle, parse_style, series_of};
use crate::interp::Interp;
use crate::value::{Array, Value};

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("plot", plot),
    ("figure", figure),
    ("hold", hold),
    ("title", label),
    ("xlabel", xlabel),
    ("ylabel", ylabel),
    ("close", close),
];

fn plot(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    if args.is_empty() {
        bail!("plot にはデータを渡してください（plot(y)、plot(x, y) など）。");
    }
    let mut series = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if is_text(&args[i]) {
            bail!("plot の {} 番目の引数は数値にしてください。", i + 1);
        }
        let (x, y) = if args.get(i + 1).is_some_and(|a| !is_text(a)) {
            i += 2;
            (Some(args[i - 2].array()?), args[i - 1].array()?)
        } else {
            i += 1;
            (None, args[i - 1].array()?)
        };
        let style = match args.get(i) {
            Some(s) if is_text(s) => {
                i += 1;
                parse_style(&text(s, "線の書式")?)?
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
    none()
}

fn figure_number(value: &Value) -> Result<u32> {
    let n = count(value.array()?, "図の番号")?;
    if n == 0 || n > u32::MAX as usize {
        bail!("図の番号は 1 以上の整数にしてください。");
    }
    Ok(n as u32)
}

fn figure(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("figure", &args, 0, 1)?;
    let id = match args.first() {
        Some(a) => figure_number(a)?,
        None => interp.figures.next_id(),
    };
    interp.figures.select(id);
    interp.figure_events.push(FigureEvent::Updated { id });
    if nargout > 0 {
        return one(Array::scalar(f64::from(id)));
    }
    none()
}

fn hold(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let options = texts("hold", &args)?;
    let figure = interp.figures.current();
    figure.hold = match options.first().map(|s| s.to_lowercase()).as_deref() {
        None => !figure.hold,
        Some("on") => true,
        Some("off") => false,
        Some(other) => bail!("hold の「{other}」は使えません（on か off）。"),
    };
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    none()
}

fn set_label(interp: &mut Interp, name: &str, args: &[Value]) -> Result<Vec<Value>> {
    let label = match texts(name, args)?.as_slice() {
        [label] => label.clone(),
        _ => bail!("「{name}」には文字列を 1 つ渡してください。"),
    };
    let figure = interp.figures.current();
    match name {
        "title" => figure.title = label,
        "xlabel" => figure.xlabel = label,
        _ => figure.ylabel = label,
    }
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    none()
}

fn label(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_label(interp, "title", &args)
}

fn xlabel(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_label(interp, "xlabel", &args)
}

fn ylabel(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_label(interp, "ylabel", &args)
}

fn close(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("close", &args, 0, 1)?;
    let ids = match args.first() {
        Some(a) if is_text(a) && text(a, "")? == "all" => interp.figures.ids(),
        Some(a) => vec![figure_number(a)?],
        None => interp.figures.current_id().into_iter().collect(),
    };
    for id in ids {
        if interp.figures.close(id) {
            interp.figure_events.push(FigureEvent::Closed { id });
        }
    }
    none()
}
