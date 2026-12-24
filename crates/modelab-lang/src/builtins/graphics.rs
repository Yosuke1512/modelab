// 図の組み込み関数。描くのは画面側で、ここでは図のデータを変えて知らせるだけ。
// plot の仲間（semilogx・semilogy・loglog・stem・stairs）は、hold off なら軸の書式を決め直す。

use super::files::resolve_path;
use super::io::write_atomically;
use super::{Builtin, array, arity, count, is_text, none, one, text, texts};
use crate::error::{Result, bail};
use crate::figure::{Axes, FigureEvent, FigureExport, ImageFormat, LineStyle, Scale, SeriesKind, parse_style, series_of};
use crate::interp::Interp;
use crate::value::{Array, Value};
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("plot", plot),
    ("semilogx", semilogx),
    ("semilogy", semilogy),
    ("loglog", loglog),
    ("stem", stem),
    ("stairs", stairs),
    ("figure", figure),
    ("gcf", gcf),
    ("subplot", subplot),
    ("hold", hold),
    ("title", title),
    ("xlabel", xlabel),
    ("ylabel", ylabel),
    ("legend", legend),
    ("grid", grid),
    ("axis", axis),
    ("xlim", xlim),
    ("ylim", ylim),
    ("clf", clf),
    ("close", close),
    ("drawnow", drawnow),
    ("figdigits", figdigits),
    ("xtickformat", xtickformat),
    ("ytickformat", ytickformat),
    ("saveas", saveas),
    ("exportgraphics", exportgraphics),
];

// 今の図の、今の軸を変えて、図が変わったことを知らせる
fn with_axes<T>(interp: &mut Interp, f: impl FnOnce(&mut Axes) -> Result<T>) -> Result<T> {
    let figure = interp.figures.current();
    let result = f(figure.current_axes_mut())?;
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    Ok(result)
}

fn draw(interp: &mut Interp, name: &str, args: Vec<Value>, kind: SeriesKind, scales: (Scale, Scale)) -> Result<Vec<Value>> {
    if args.is_empty() {
        bail!("{name} にはデータを渡してください（{name}(y)、{name}(x, y) など）。", "{name} needs data ({name}(y), {name}(x, y) and so on).");
    }
    let mut series = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if is_text(&args[i]) {
            bail!("{name} の {} 番目の引数は数値にしてください。", "Argument {} of {name} must be numeric.", i + 1);
        }
        let (x, y) = if args.get(i + 1).is_some_and(|a| !is_text(a)) {
            i += 2;
            (Some(args[i - 2].array()?), args[i - 1].array()?)
        } else {
            i += 1;
            (None, args[i - 1].array()?)
        };
        if x.is_some_and(|x| x.is_complex()) || y.is_complex() {
            bail!("{name} に複素数は渡せません。real と imag で分けるか、plot(real(z), imag(z)) のように描いてください。", "{name} does not accept complex numbers. Split them with real and imag, or plot as plot(real(z), imag(z)).");
        }
        let style = match args.get(i) {
            Some(s) if is_text(s) => {
                i += 1;
                parse_style(&text(s, pick("線の書式", "the line style"))?)?
            }
            _ => LineStyle::default(),
        };
        series.extend(series_of(x, y, &style, kind).map_err(|mut e| {
            e.message = format!("{name}: {}", e.message);
            e
        })?);
    }
    with_axes(interp, |axes| {
        if !axes.hold {
            axes.reset();
            (axes.xscale, axes.yscale) = scales;
        }
        axes.series.extend(series);
        Ok(())
    })?;
    none()
}

fn plot(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    draw(interp, "plot", args, SeriesKind::Line, (Scale::Linear, Scale::Linear))
}

fn semilogx(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    draw(interp, "semilogx", args, SeriesKind::Line, (Scale::Log, Scale::Linear))
}

fn semilogy(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    draw(interp, "semilogy", args, SeriesKind::Line, (Scale::Linear, Scale::Log))
}

fn loglog(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    draw(interp, "loglog", args, SeriesKind::Line, (Scale::Log, Scale::Log))
}

fn stem(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    draw(interp, "stem", args, SeriesKind::Stem, (Scale::Linear, Scale::Linear))
}

fn stairs(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    draw(interp, "stairs", args, SeriesKind::Stairs, (Scale::Linear, Scale::Linear))
}

fn figure_number(value: &Value) -> Result<u32> {
    let n = count(value.array()?, pick("図の番号", "the figure number"))?;
    if n == 0 || n > u32::MAX as usize {
        bail!("図の番号は 1 以上の整数にしてください。", "The figure number must be a positive integer.");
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

// 今の図の番号（なければ作る）
fn gcf(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("gcf", &args, 0, 0)?;
    let created = interp.figures.current_id().is_none();
    let id = interp.figures.current().id;
    if created {
        interp.figure_events.push(FigureEvent::Updated { id });
    }
    one(Array::scalar(f64::from(id)))
}

// subplot(m, n, p)、subplot(mnp)（subplot(211) など）
fn subplot(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("subplot", &args, 1, 3)?;
    let (rows, cols, position) = match args.as_slice() {
        [mnp] => {
            let v = count(mnp.array()?, pick("subplot の位置", "the subplot position"))?;
            if !(111..=999).contains(&v) {
                bail!("subplot(mnp) の mnp は 3 桁の数にしてください（subplot(211) など）。", "mnp in subplot(mnp) must be a 3-digit number (such as subplot(211)).");
            }
            (v / 100, v / 10 % 10, v % 10)
        }
        [m, n, p] => (count(m.array()?, pick("subplot の行の数", "the number of rows in subplot"))?, count(n.array()?, pick("subplot の列の数", "the number of columns in subplot"))?, count(p.array()?, pick("subplot の位置", "the subplot position"))?),
        _ => bail!("subplot は subplot(m, n, p) の形で使ってください。", "Use subplot as subplot(m, n, p)."),
    };
    let figure = interp.figures.current();
    figure.subplot(rows, cols, position)?;
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    none()
}

fn hold(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let options = texts("hold", &args)?;
    with_axes(interp, |axes| {
        axes.hold = match options.first().map(|s| s.to_lowercase()).as_deref() {
            None => !axes.hold,
            Some("on" | "all") => true,
            Some("off") => false,
            Some(other) => bail!("hold の「{other}」は使えません（on か off）。", "Unknown option '{other}' for hold (on or off)."),
        };
        Ok(())
    })?;
    none()
}

// title('…')、xlabel('…')、ylabel('…')。後ろの 'FontSize' などの組は無視する
fn set_label(interp: &mut Interp, name: &str, args: &[Value], set: fn(&mut Axes, String)) -> Result<Vec<Value>> {
    arity(name, args, 1, usize::MAX)?;
    let label = text(&args[0], &tr!("「{name}」の文字", "the text in '{name}'"))?;
    with_axes(interp, |axes| {
        set(axes, label);
        Ok(())
    })?;
    none()
}

fn title(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_label(interp, "title", &args, |axes, s| axes.title = s)
}

fn xlabel(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_label(interp, "xlabel", &args, |axes, s| axes.xlabel = s)
}

fn ylabel(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_label(interp, "ylabel", &args, |axes, s| axes.ylabel = s)
}

// legend('a', 'b', …)、legend show / off / hide、legend(…, 'Location', 'best')
fn legend(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let words = texts("legend", &args)?;
    // 'Location' などの名前と値の組は無視する
    let mut labels = Vec::new();
    let mut k = 0;
    while k < words.len() {
        if ["location", "orientation", "fontsize", "box"].contains(&words[k].to_lowercase().as_str()) {
            k += 2;
            continue;
        }
        labels.push(words[k].clone());
        k += 1;
    }
    with_axes(interp, |axes| {
        match labels.first().map(|s| s.to_lowercase()).as_deref() {
            Some("off" | "hide") if labels.len() == 1 => axes.legend = false,
            Some("show" | "on") if labels.len() == 1 => axes.legend = true,
            _ => {
                axes.legend = true;
                for (i, series) in axes.series.iter_mut().enumerate() {
                    series.label = Some(labels.get(i).cloned().unwrap_or_else(|| format!("data{}", i + 1)));
                }
            }
        }
        Ok(())
    })?;
    none()
}

fn grid(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let options = texts("grid", &args)?;
    with_axes(interp, |axes| {
        axes.grid = match options.first().map(|s| s.to_lowercase()).as_deref() {
            None => !axes.grid,
            Some("on" | "minor") => true,
            Some("off") => false,
            Some(other) => bail!("grid の「{other}」は使えません（on か off）。", "Unknown option '{other}' for grid (on or off)."),
        };
        Ok(())
    })?;
    none()
}

fn limits(value: &Value, what: &str) -> Result<[f64; 2]> {
    let a = value.array()?;
    // NaN を含むときも、範囲として認めない
    if a.numel() != 2 || a.data[0].partial_cmp(&a.data[1]) != Some(std::cmp::Ordering::Less) {
        bail!("{what}は [小さい値 大きい値] の形にしてください。", "{what} must be of the form [min max].");
    }
    Ok([a.data[0], a.data[1]])
}

// データの範囲（axis tight）
fn data_range(axes: &Axes, y: bool) -> Option<[f64; 2]> {
    let values = axes.series.iter().flat_map(|s| if y { &s.y } else { &s.x }).copied().filter(|v| v.is_finite());
    let (lo, hi) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    (lo < hi).then_some([lo, hi])
}

// axis([xmin xmax ymin ymax])、axis auto、axis tight
fn axis(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("axis", &args, 1, usize::MAX)?;
    if !is_text(&args[0]) {
        let a = array(&args, 0)?;
        if a.numel() != 4 {
            bail!("axis の範囲は [xmin xmax ymin ymax] の形にしてください。", "The axis limits must be of the form [xmin xmax ymin ymax].");
        }
        let x = limits(&Array::row(a.data[..2].to_vec()).into(), pick("axis の x の範囲", "The x limits in axis"))?;
        let y = limits(&Array::row(a.data[2..].to_vec()).into(), pick("axis の y の範囲", "The y limits in axis"))?;
        with_axes(interp, |axes| {
            axes.xlim = Some(x);
            axes.ylim = Some(y);
            Ok(())
        })?;
        return none();
    }
    for option in texts("axis", &args)? {
        match option.to_lowercase().as_str() {
            "auto" => with_axes(interp, |axes| {
                axes.xlim = None;
                axes.ylim = None;
                Ok(())
            })?,
            // 縦と横の 1 目盛りの長さをそろえる・やめる
            "equal" => with_axes(interp, |axes| {
                axes.equal = true;
                Ok(())
            })?,
            "normal" => with_axes(interp, |axes| {
                axes.equal = false;
                Ok(())
            })?,
            "tight" => with_axes(interp, |axes| {
                axes.xlim = data_range(axes, false);
                axes.ylim = data_range(axes, true);
                Ok(())
            })?,
            "on" | "square" | "image" | "off" => interp.warn(tr!("axis {option} はまだ使えません。", "axis {option} is not supported yet.")),
            other => bail!("axis の「{other}」は使えません（[xmin xmax ymin ymax]、auto、tight、equal、normal）。", "Unknown option '{other}' for axis ([xmin xmax ymin ymax], auto, tight, equal, normal)."),
        }
    }
    none()
}

fn set_limits(interp: &mut Interp, name: &str, args: &[Value], y: bool) -> Result<Vec<Value>> {
    arity(name, args, 0, 1)?;
    let Some(arg) = args.first() else {
        // xlim() は今の範囲（決めていなければデータの範囲）を返す
        let figure = interp.figures.current();
        let axes = figure.current_axes();
        let range = if y { axes.ylim } else { axes.xlim }.or_else(|| data_range(axes, y)).unwrap_or([0.0, 1.0]);
        return one(Array::row(range.to_vec()));
    };
    let range = if is_text(arg) {
        match text(arg, "")?.as_str() {
            "auto" => None,
            other => bail!("{name} の「{other}」は使えません（[小さい値 大きい値] か 'auto'）。", "Unknown option '{other}' for {name} ([min max] or 'auto')."),
        }
    } else {
        Some(limits(arg, &tr!("{name} の範囲", "The limits in {name}"))?)
    };
    with_axes(interp, |axes| {
        if y {
            axes.ylim = range;
        } else {
            axes.xlim = range;
        }
        Ok(())
    })?;
    none()
}

fn xlim(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_limits(interp, "xlim", &args, false)
}

fn ylim(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_limits(interp, "ylim", &args, true)
}

fn clf(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("clf", &args, 0, 1)?;
    let figure = interp.figures.current();
    figure.clear();
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    none()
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

// 実行の途中でも図を描き直す（アニメーションなど）
fn drawnow(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let _ = texts("drawnow", &args)?;
    interp.flush_figures();
    none()
}

// figdigits(n)、figdigits auto: 今の図の、目盛りの数値の有効数字（auto なら設定ファイルの値）
fn figdigits(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("figdigits", &args, 1, 1)?;
    let digits = if is_text(&args[0]) {
        match text(&args[0], "")?.to_lowercase().as_str() {
            "auto" => None,
            // figdigits 3 の形
            word => Some(word.parse::<f64>().unwrap_or(f64::NAN)),
        }
    } else {
        Some(array(&args, 0)?).map(|a| if a.numel() == 1 { a.data[0] } else { f64::NAN })
    };
    if digits.is_some_and(|d| !(1.0..=8.0).contains(&d) || d.fract() != 0.0) {
        bail!("figdigits の桁数は 1 から 8 までの整数か 'auto' にしてください。", "The number of digits for figdigits must be a whole number from 1 to 8, or 'auto'.");
    }
    let figure = interp.figures.current();
    figure.digits = digits.map(|d| d as u32);
    figure.digits_set += 1;
    let id = figure.id;
    interp.figure_events.push(FigureEvent::Updated { id });
    none()
}

// 数字を読み飛ばす。2 けたまでなら真（長すぎる桁数の指定で画面が固まらないように）
fn short_number(chars: &mut std::iter::Peekable<std::str::Chars>) -> bool {
    let mut length = 0;
    while chars.next_if(char::is_ascii_digit).is_some() {
        length += 1;
    }
    length <= 2
}

// 目盛りの書式を確かめて、printf の形にそろえる。変換（%f など）は 1 つだけ
fn tick_format(name: &str, format: &str) -> Result<String> {
    let full = match format.to_lowercase().as_str() {
        "usd" => "$%,.2f",
        "eur" => "€%,.2f",
        "gbp" => "£%,.2f",
        "jpy" => "¥%,d",
        "degrees" => "%g°",
        "percentage" => "%g%%",
        _ => format,
    };
    let mut conversions = 0;
    let mut chars = full.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' || chars.next_if_eq(&'%').is_some() {
            continue;
        }
        while chars.next_if(|c| "-+ 0#,".contains(*c)).is_some() {}
        let mut valid = short_number(&mut chars);
        if chars.next_if_eq(&'.').is_some() {
            valid &= short_number(&mut chars);
        }
        if !valid || !chars.next().is_some_and(|c| "difgGeE".contains(c)) {
            conversions = 0;
            break;
        }
        conversions += 1;
    }
    if conversions != 1 {
        bail!(
            "{name} の書式「{format}」は使えません。'%.2f'、'%g'、'%d'、'%.1e' のように、数の書式を 1 つ入れてください。",
            "Invalid format '{format}' for {name}. Use exactly one number format, such as '%.2f', '%g', '%d' or '%.1e'."
        );
    }
    Ok(full.to_string())
}

// xtickformat('%.2f')、xtickformat auto。引数がなければ、今の書式を返す
fn set_tick_format(interp: &mut Interp, name: &str, args: &[Value], field: fn(&mut Axes) -> &mut Option<String>) -> Result<Vec<Value>> {
    arity(name, args, 0, 1)?;
    let Some(arg) = args.first() else {
        let current = field(interp.figures.current().current_axes_mut()).clone();
        return one(Array::text(&current.unwrap_or_else(|| "%g".into())));
    };
    let format = text(arg, &tr!("{name} の書式", "the format in {name}"))?;
    let format = if format.eq_ignore_ascii_case("auto") { None } else { Some(tick_format(name, &format)?) };
    with_axes(interp, |axes| {
        *field(axes) = format;
        Ok(())
    })?;
    none()
}

fn xtickformat(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_tick_format(interp, "xtickformat", &args, |axes| &mut axes.xtick_format)
}

fn ytickformat(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    set_tick_format(interp, "ytickformat", &args, |axes| &mut axes.ytick_format)
}

const DEFAULT_RESOLUTION: f64 = 150.0;

// 図 number を画像にして、file に書く。形式は format、なければ拡張子で決める
fn write_image(interp: &mut Interp, name: &str, number: &Value, file: &Value, format: Option<String>, resolution: f64) -> Result<Vec<Value>> {
    let id = if is_text(number) {
        bail!("{name} の 1 つ目の引数は図にしてください（{name}(gcf, 'a.png') など）。", "The first argument of {name} must be a figure (such as {name}(gcf, 'a.png')).")
    } else {
        figure_number(number)?
    };
    let file = text(file, pick("ファイルの名前", "the file name"))?;
    let mut path = resolve_path(interp, &file);
    let extension = path.extension().map(|e| e.to_string_lossy().into_owned());
    let kind = format.clone().or_else(|| extension.clone()).unwrap_or_default();
    let image = match kind.to_lowercase().as_str() {
        "png" => ImageFormat::Png,
        "svg" => ImageFormat::Svg,
        "" => bail!("{name} のファイルの名前には .png か .svg を付けてください。", "Add .png or .svg to the file name for {name}."),
        other => bail!("{name} で「{other}」の形式には保存できません（png か svg）。", "{name} cannot save in the '{other}' format (png or svg)."),
    };
    if extension.is_none() {
        path.set_extension(kind.to_lowercase());
    }
    let Some(figure) = interp.figures.get(id).cloned() else {
        bail!("図 {id} がありません。", "Figure {id} does not exist.");
    };
    let bytes = interp.export_figure(FigureExport { figure, format: image, resolution })?;
    write_atomically(&path, &bytes)?;
    none()
}

// saveas(fig, 'a.png')、saveas(fig, 'a', 'png')
fn saveas(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("saveas", &args, 2, 3)?;
    let format = args.get(2).map(|a| text(a, pick("saveas の形式", "the format for saveas"))).transpose()?;
    write_image(interp, "saveas", &args[0], &args[1], format, DEFAULT_RESOLUTION)
}

// exportgraphics(fig, 'a.png', 'Resolution', 300)
fn exportgraphics(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("exportgraphics", &args, 2, usize::MAX)?;
    let mut resolution = DEFAULT_RESOLUTION;
    for pair in args[2..].chunks(2) {
        let option = text(&pair[0], pick("exportgraphics の設定の名前", "the option name for exportgraphics"))?;
        let [_, value] = pair else {
            bail!("exportgraphics の「{option}」に値がありません。", "The option '{option}' for exportgraphics has no value.");
        };
        if option.eq_ignore_ascii_case("resolution") {
            let a = value.array()?;
            if a.numel() != 1 || is_text(value) || !(10.0..=1200.0).contains(&a.data[0]) {
                bail!("exportgraphics の Resolution は 10 から 1200 までの数にしてください。", "Resolution for exportgraphics must be a number from 10 to 1200.");
            }
            resolution = a.data[0];
        } else {
            interp.warn(tr!("exportgraphics の「{option}」はまだ使えないので、無視しました。", "Ignored the option '{option}' for exportgraphics: it is not supported yet."));
        }
    }
    write_image(interp, "exportgraphics", &args[0], &args[1], None, resolution)
}
