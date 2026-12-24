// 文字列の組み込み関数と、sprintf / fprintf の書式。
//
// 書式は C の printf に合わせる（%d %i %u %f %e %g %s %c %x %o と、フラグ - + 空白 0 #、幅、精度）。
// MATLAB と同じく、引数の要素を使い切るまで書式を繰り返し、\n などのエスケープは書式の中で読む。

use super::{Builtin, array, arity, count, is_text, none, number, one, text};
use crate::ast::Stmt;
use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::parser::parse;
use crate::value::{Array, Class, Value};
use crate::lang::pick;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("sprintf", sprintf),
    ("fprintf", fprintf),
    ("num2str", num2str),
    ("int2str", int2str),
    ("mat2str", mat2str),
    ("str2num", str2num),
    ("str2double", str2double),
    ("strcat", strcat),
    ("strcmp", strcmp),
    ("strcmpi", strcmpi),
    ("upper", upper),
    ("lower", lower),
    ("strrep", strrep),
    ("strtrim", strtrim),
    ("blanks", blanks),
    ("newline", newline),
];

// ==== 書式 ====

#[derive(Debug)]
enum Piece {
    Text(String),
    Conv(Conv),
}

#[derive(Debug, Default)]
struct Conv {
    left: bool,
    plus: bool,
    space: bool,
    zero: bool,
    alternate: bool,
    width: Option<usize>,
    precision: Option<usize>,
    kind: char,
}

// 書式に渡す値。文字の配列は 1 つの文字列として扱う
enum Atom {
    Num(f64),
    Text(String),
}

fn parse_spec(spec: &str) -> Result<Vec<Piece>> {
    let mut pieces = Vec::new();
    let mut literal = String::new();
    let mut chars = spec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => literal.push('\n'),
                Some('t') => literal.push('\t'),
                Some('r') => literal.push('\r'),
                Some('a') => literal.push('\u{7}'),
                Some('b') => literal.push('\u{8}'),
                Some('f') => literal.push('\u{c}'),
                Some('v') => literal.push('\u{b}'),
                Some('\\') => literal.push('\\'),
                Some(other) => {
                    literal.push('\\');
                    literal.push(other);
                }
                None => literal.push('\\'),
            },
            '%' if chars.peek() == Some(&'%') => {
                chars.next();
                literal.push('%');
            }
            '%' => {
                let mut conv = Conv::default();
                while let Some(&f) = chars.peek() {
                    match f {
                        '-' => conv.left = true,
                        '+' => conv.plus = true,
                        ' ' => conv.space = true,
                        '0' => conv.zero = true,
                        '#' => conv.alternate = true,
                        _ => break,
                    }
                    chars.next();
                }
                let mut digits = String::new();
                while let Some(&d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                    digits.push(d);
                    chars.next();
                }
                conv.width = digits.parse().ok();
                if chars.peek() == Some(&'.') {
                    chars.next();
                    let mut digits = String::new();
                    while let Some(&d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                        digits.push(d);
                        chars.next();
                    }
                    conv.precision = Some(digits.parse().unwrap_or(0));
                }
                // 長さの修飾子（%ld など）は読み飛ばす
                while matches!(chars.peek(), Some('l' | 'h')) {
                    chars.next();
                }
                match chars.next() {
                    Some(k @ ('d' | 'i' | 'u' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 's' | 'c' | 'x' | 'X' | 'o')) => conv.kind = k,
                    Some('*') => bail!("書式の幅に「*」は使えません。", "'*' cannot be used for the width in a format."),
                    Some(other) => bail!("書式「%{other}」は使えません。", "Unknown format '%{other}'."),
                    None => bail!("書式が「%」で終わっています。", "The format ends with '%'."),
                }
                if !literal.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut literal)));
                }
                pieces.push(Piece::Conv(conv));
            }
            _ => literal.push(c),
        }
    }
    if !literal.is_empty() {
        pieces.push(Piece::Text(literal));
    }
    Ok(pieces)
}

fn atoms(args: &[Value]) -> Result<Vec<Atom>> {
    let mut atoms = Vec::new();
    for arg in args {
        let a = arg.array()?;
        if a.class == Class::Char {
            // 列優先で並べた文字（MATLAB と同じ）
            atoms.push(Atom::Text(a.data.iter().map(|&x| char::from_u32(x as u32).unwrap_or('\u{FFFD}')).collect()));
        } else {
            atoms.extend(a.data.iter().map(|&x| Atom::Num(x)));
        }
    }
    Ok(atoms)
}

/// sprintf(spec, args…) の結果
pub(crate) fn format(spec: &str, args: &[Value]) -> Result<String> {
    let pieces = parse_spec(spec)?;
    let atoms = atoms(args)?;
    let mut out = String::new();
    let has_conv = pieces.iter().any(|p| matches!(p, Piece::Conv(_)));
    // 値がなければ、書式の文字だけを書く（変換は飛ばす）
    if atoms.is_empty() || !has_conv {
        for piece in &pieces {
            if let Piece::Text(t) = piece {
                out.push_str(t);
            }
        }
        return Ok(out);
    }
    let mut next = 0;
    'outer: loop {
        for piece in &pieces {
            match piece {
                Piece::Text(t) => out.push_str(t),
                Piece::Conv(conv) => {
                    let Some(atom) = atoms.get(next) else { break 'outer };
                    out.push_str(&convert(conv, atom));
                    next += 1;
                }
            }
        }
        if next >= atoms.len() {
            break;
        }
    }
    Ok(out)
}

fn pad(conv: &Conv, body: String, numeric: bool) -> String {
    let width = conv.width.unwrap_or(0);
    let len = body.chars().count();
    if len >= width {
        return body;
    }
    let fill = width - len;
    if conv.left {
        return body + &" ".repeat(fill);
    }
    if conv.zero && numeric {
        // 符号の後ろに 0 を詰める
        let sign_len = usize::from(body.starts_with(['-', '+', ' ']));
        let (sign, digits) = body.split_at(sign_len);
        return format!("{sign}{}{digits}", "0".repeat(fill));
    }
    " ".repeat(fill) + &body
}

fn sign_prefix(conv: &Conv, negative: bool) -> &'static str {
    if negative {
        "-"
    } else if conv.plus {
        "+"
    } else if conv.space {
        " "
    } else {
        ""
    }
}

fn exponent_form(x: f64, precision: usize, upper: bool) -> String {
    let s = format!("{x:.precision$e}");
    let (mantissa, exponent) = s.split_once('e').expect("指数表記には e がある");
    let e: i32 = exponent.parse().unwrap_or(0);
    let marker = if upper { 'E' } else { 'e' };
    format!("{mantissa}{marker}{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

fn trim_fraction(s: &str) -> String {
    match s.find(['e', 'E']) {
        Some(at) => {
            let (mantissa, exponent) = s.split_at(at);
            format!("{}{exponent}", trim_fraction(mantissa))
        }
        None if s.contains('.') => s.trim_end_matches('0').trim_end_matches('.').to_string(),
        None => s.to_string(),
    }
}

fn general_form(x: f64, precision: usize, conv: &Conv) -> String {
    let p = precision.max(1);
    let e_form = exponent_form(x, p - 1, conv.kind == 'G');
    let exponent: i32 = e_form[e_form.find(['e', 'E']).expect("e がある") + 1..].parse().unwrap_or(0);
    let s = if exponent < -4 || exponent >= p as i32 {
        e_form
    } else {
        let decimals = (p as i32 - 1 - exponent).max(0) as usize;
        format!("{x:.decimals$}")
    };
    if conv.alternate { s } else { trim_fraction(&s) }
}

fn convert(conv: &Conv, atom: &Atom) -> String {
    let x = match atom {
        Atom::Text(t) => {
            let t = match (conv.kind, conv.precision) {
                ('s', Some(p)) => t.chars().take(p).collect(),
                _ => t.clone(),
            };
            return pad(conv, t, false);
        }
        Atom::Num(x) => *x,
    };
    if !x.is_finite() && conv.kind != 'c' {
        let body = if x.is_nan() { "NaN".to_string() } else { format!("{}Inf", sign_prefix(conv, x < 0.0)) };
        return pad(conv, body, false);
    }
    let integral = x.fract() == 0.0;
    let body = match conv.kind {
        'd' | 'i' | 'u' if integral => format!("{}{}", sign_prefix(conv, x < 0.0), x.abs() as u128),
        // 整数でない値を %d で書くと、MATLAB と同じく %e にする
        'd' | 'i' | 'u' => format!("{}{}", sign_prefix(conv, x < 0.0), exponent_form(x.abs(), 6, false)),
        'f' | 'F' => format!("{}{:.*}", sign_prefix(conv, x < 0.0), conv.precision.unwrap_or(6), x.abs()),
        'e' | 'E' => format!("{}{}", sign_prefix(conv, x < 0.0), exponent_form(x.abs(), conv.precision.unwrap_or(6), conv.kind == 'E')),
        'g' | 'G' => format!("{}{}", sign_prefix(conv, x < 0.0), general_form(x.abs(), conv.precision.unwrap_or(6), conv)),
        'x' | 'X' | 'o' if integral && x >= 0.0 => {
            let n = x as u64;
            let s = match conv.kind {
                'x' => format!("{n:x}"),
                'X' => format!("{n:X}"),
                _ => format!("{n:o}"),
            };
            if conv.alternate && n != 0 { format!("{}{s}", if conv.kind == 'o' { "0" } else { "0x" }) } else { s }
        }
        'x' | 'X' | 'o' => exponent_form(x, 6, false),
        // 数値を %s・%c で書くと、整数なら文字にする
        's' | 'c' if integral && x >= 0.0 => char::from_u32(x as u32).map(String::from).unwrap_or_default(),
        _ => general_form(x, 6, conv),
    };
    pad(conv, body, matches!(conv.kind, 'd' | 'i' | 'u' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'x' | 'X' | 'o'))
}

fn sprintf(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("sprintf", &args, 1, usize::MAX)?;
    let spec = text(&args[0], pick("sprintf の書式", "the format in sprintf"))?;
    one(Array::text(&format(&spec, &args[1..])?))
}

// fprintf(書式, …)、fprintf(fid, 書式, …)
fn fprintf(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("fprintf", &args, 1, usize::MAX)?;
    let mut rest = &args[..];
    let mut fid = 1;
    if !is_text(&args[0]) && args.len() >= 2 {
        let value = number(array(&args, 0)?, pick("fprintf のファイル番号", "the file identifier in fprintf"))?;
        if value.fract() != 0.0 {
            bail!("fprintf のファイル番号は整数にしてください（{}）。", "The file identifier in fprintf must be an integer ({}).", fmt_g(value, 5));
        }
        fid = value as i32;
        rest = &args[1..];
    }
    let spec = text(&rest[0], pick("fprintf の書式", "the format in fprintf"))?;
    let out = format(&spec, &rest[1..])?;
    let bytes = out.len();
    // 1 と 2 はコンソール、3 からは fopen で開いたファイル
    if fid >= 3 {
        interp.open_files.write(fid, &out)?;
    } else {
        interp.print(out);
    }
    if nargout > 0 {
        return one(Array::scalar(bytes as f64));
    }
    none()
}

// ==== 数値と文字列の変換 ====

fn num_text(x: f64, digits: Option<usize>) -> String {
    if !x.is_finite() {
        return fmt_g(x, 5);
    }
    let digits = match digits {
        Some(d) => d,
        None if x.fract() == 0.0 => return format!("{}", x as i64),
        // MATLAB の num2str と同じく、整数部の桁数 + 4 桁
        None => (x.abs().log10().ceil().max(1.0) as usize) + 4,
    };
    let conv = Conv { precision: Some(digits), kind: 'g', ..Conv::default() };
    format!("{}{}", if x < 0.0 { "-" } else { "" }, general_form(x.abs(), digits, &conv))
}

// 行ごとに要素を 2 つの空白で区切り、列の幅をそろえた文字の行列。複素数は「1+2i」の形
fn rows_text(a: &Array, cell: impl Fn(f64) -> String) -> Array {
    let cells: Vec<String> = (0..a.numel())
        .map(|i| {
            if !a.is_complex() {
                return cell(a.data[i]);
            }
            let im = a.im(i);
            format!("{}{}{}i", cell(a.data[i]), if im < 0.0 { '-' } else { '+' }, cell(im.abs()))
        })
        .collect();
    let width = cells.iter().map(|c| c.chars().count()).max().unwrap_or(0);
    let lines: Vec<String> = (0..a.rows)
        .map(|r| (0..a.cols).map(|c| format!("{:>width$}", cells[c * a.rows + r])).collect::<Vec<_>>().join("  "))
        .collect();
    char_matrix(&lines)
}

fn char_matrix(lines: &[String]) -> Array {
    let cols = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let rows = lines.len();
    if rows == 0 || cols == 0 {
        return Array::text("");
    }
    let padded: Vec<Vec<char>> = lines.iter().map(|l| format!("{l:<cols$}").chars().collect()).collect();
    let mut data = Vec::with_capacity(rows * cols);
    for c in 0..cols {
        for line in &padded {
            data.push(f64::from(line[c] as u32));
        }
    }
    Array::new(Class::Char, rows, cols, data)
}

fn num2str(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("num2str", &args, 1, 2)?;
    let a = array(&args, 0)?;
    if a.class == Class::Char {
        return one(a.clone());
    }
    match args.get(1) {
        Some(spec) if is_text(spec) => {
            let spec = text(spec, "")?;
            let lines: Vec<String> = (0..a.rows)
                .map(|r| {
                    let row: Vec<Value> = vec![Array::row((0..a.cols).map(|c| a.get(r, c)).collect()).into()];
                    format(&spec, &row)
                })
                .collect::<Result<_>>()?;
            one(char_matrix(&lines))
        }
        Some(digits) => {
            let digits = count(digits.array()?, pick("num2str の桁数", "the precision in num2str"))?;
            one(rows_text(a, |x| num_text(x, Some(digits))))
        }
        None => one(rows_text(a, |x| num_text(x, None))),
    }
}

fn int2str(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("int2str", &args, 1, 1)?;
    one(rows_text(array(&args, 0)?, |x| num_text(x.round(), None)))
}

fn mat2str(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("mat2str", &args, 1, 2)?;
    let a = array(&args, 0)?;
    let digits = match args.get(1) {
        Some(d) => count(d.array()?, pick("mat2str の桁数", "the precision in mat2str"))?,
        None => 15,
    };
    let real_cell = |x: f64| match a.class {
        Class::Logical => if x != 0.0 { "true" } else { "false" }.to_string(),
        _ => fmt_g(x, digits),
    };
    let cell_at = |i: usize| {
        if !a.is_complex() {
            return real_cell(a.data[i]);
        }
        let im = a.im(i);
        format!("{}{}{}i", real_cell(a.data[i]), if im < 0.0 { '-' } else { '+' }, real_cell(im.abs()))
    };
    let s = if a.class == Class::Char {
        let rows: Vec<String> = (0..a.rows).map(|r| format!("'{}'", a.row_text(r))).collect();
        if rows.len() == 1 { rows[0].clone() } else { format!("[{}]", rows.join(";")) }
    } else if a.is_scalar() {
        cell_at(0)
    } else {
        let rows: Vec<String> = (0..a.rows).map(|r| (0..a.cols).map(|c| cell_at(c * a.rows + r)).collect::<Vec<_>>().join(" ")).collect();
        format!("[{}]", rows.join(";"))
    };
    one(Array::text(&s))
}

fn str2num(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("str2num", &args, 1, 1)?;
    let s = text(&args[0], pick("str2num の引数", "the argument of str2num"))?;
    let empty = || one(Array::empty());
    let Ok(program) = parse(&s, &|_| false) else { return empty() };
    match program.statements.as_slice() {
        [statement] => match &statement.stmt {
            Stmt::Expr(expr) => match interp.eval_expr(expr) {
                Ok(value) => Ok(vec![value]),
                Err(_) => empty(),
            },
            _ => empty(),
        },
        _ => empty(),
    }
}

fn str2double(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("str2double", &args, 1, 1)?;
    let value = match &args[0] {
        v if is_text(v) => {
            let s = text(v, "")?;
            let t = s.trim();
            match t.to_lowercase().as_str() {
                "inf" | "+inf" => f64::INFINITY,
                "-inf" => f64::NEG_INFINITY,
                "nan" => f64::NAN,
                _ => t.parse().unwrap_or(f64::NAN),
            }
        }
        _ => f64::NAN,
    };
    one(Array::scalar(value))
}

// 文字列をつなぐ。文字の引数の末尾の空白は取り除く（MATLAB と同じ）
fn strcat(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let mut s = String::new();
    for arg in &args {
        let a = arg.array()?;
        if a.class == Class::Char {
            s.push_str(a.to_text().trim_end());
        } else {
            s.extend(a.data.iter().map(|&x| char::from_u32(x as u32).unwrap_or('\u{FFFD}')));
        }
    }
    one(Array::text(&s))
}

fn compare(args: &[Value], name: &str, fold: bool) -> Result<Vec<Value>> {
    arity(name, args, 2, 2)?;
    let equal = match (&args[0], &args[1]) {
        (a, b) if is_text(a) && is_text(b) => {
            let (x, y) = (a.array()?, b.array()?);
            let (s, t) = (x.to_text(), y.to_text());
            x.rows == y.rows && x.cols == y.cols && if fold { s.to_lowercase() == t.to_lowercase() } else { s == t }
        }
        _ => false,
    };
    one(Array::logical(equal))
}

fn strcmp(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    compare(&args, "strcmp", false)
}

fn strcmpi(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    compare(&args, "strcmpi", true)
}

fn map_text(name: &str, args: &[Value], f: fn(&str) -> String) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    if a.class != Class::Char {
        return one(a.clone());
    }
    let lines: Vec<String> = (0..a.rows).map(|r| f(&a.row_text(r))).collect();
    one(if lines.len() == 1 { Array::text(&lines[0]) } else { char_matrix(&lines) })
}

fn upper(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map_text("upper", &args, str::to_uppercase)
}

fn lower(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map_text("lower", &args, str::to_lowercase)
}

fn strtrim(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    map_text("strtrim", &args, |s| s.trim().to_string())
}

fn strrep(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("strrep", &args, 3, 3)?;
    let s = text(&args[0], pick("strrep の文字列", "the string in strrep"))?;
    let from = text(&args[1], pick("strrep の置き換える文字列", "the old text in strrep"))?;
    let to = text(&args[2], pick("strrep の置き換え後の文字列", "the new text in strrep"))?;
    if from.is_empty() {
        return one(Array::text(&s));
    }
    one(Array::text(&s.replace(&from, &to)))
}

fn blanks(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("blanks", &args, 1, 1)?;
    let n = count(array(&args, 0)?, pick("blanks の数", "the count in blanks"))?;
    one(Array::text(&" ".repeat(n)))
}

fn newline(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("newline", &args, 0, 0)?;
    one(Array::text("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(spec: &str, values: &[f64]) -> String {
        let args: Vec<Value> = values.iter().map(|&x| Array::scalar(x).into()).collect();
        format(spec, &args).unwrap()
    }

    #[test]
    fn printf_like() {
        assert_eq!(f("%d\\n", &[42.0]), "42\n");
        assert_eq!(f("%5.2f|", &[1.23456]), " 1.23|");
        assert_eq!(f("%-5d|", &[7.0]), "7    |");
        assert_eq!(f("%05.1f", &[-2.5]), "-02.5");
        assert_eq!(f("%+d", &[3.0]), "+3");
        assert_eq!(f("%e", &[12345.678]), "1.234568e+04");
        assert_eq!(f("%g %g %g", &[0.0001, 123456.0, 1234567.0]), "0.0001 123456 1.23457e+06");
        assert_eq!(f("%d", &[1.5]), "1.500000e+00");
        assert_eq!(f("%x %o", &[255.0, 8.0]), "ff 10");
        assert_eq!(f("100%%", &[]), "100%");
    }

    #[test]
    fn format_repeats_until_values_run_out() {
        assert_eq!(f("%d, ", &[1.0, 2.0, 3.0]), "1, 2, 3, ");
        assert_eq!(f("(%d %d)\\n", &[1.0, 2.0, 3.0]), "(1 2)\n(3 ");
        assert_eq!(f("no values\\n", &[]), "no values\n");
        assert_eq!(f("x = %d\\n", &[]), "x = \n");
    }

    #[test]
    fn text_values() {
        let args: Vec<Value> = vec![Array::text("abc").into(), Array::scalar(2.0).into()];
        assert_eq!(format("%s=%d", &args).unwrap(), "abc=2");
        assert_eq!(format("[%5s]", &[Array::text("ab").into()]).unwrap(), "[   ab]");
        assert_eq!(f("%s", &[65.0]), "A");
        assert_eq!(f("%f %d", &[f64::NAN, f64::NEG_INFINITY]), "NaN -Inf");
    }

    #[test]
    fn num_texts() {
        assert_eq!(num_text(std::f64::consts::PI, None), "3.1416");
        assert_eq!(num_text(123.456, None), "123.456");
        assert_eq!(num_text(42.0, None), "42");
        assert_eq!(num_text(-0.5, None), "-0.5");
        assert_eq!(num_text(std::f64::consts::PI, Some(8)), "3.1415927");
    }
}
