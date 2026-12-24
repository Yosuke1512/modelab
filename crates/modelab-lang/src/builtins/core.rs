// 言語とワークスペースの組み込み関数（定数、nargin、error、関数ハンドル、表示、変数の操作、時間）。

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Builtin, arity, array, dims, is_text, none, number, one, text, texts};
use crate::display;
use crate::error::{Error, Result, bail};
use crate::interp::Interp;
use crate::parser::parse;
use crate::value::{Array, Class, FuncHandle, Value};
use crate::ast::Stmt;
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("pi", pi),
    ("Inf", inf),
    ("inf", inf),
    ("NaN", nan),
    ("nan", nan),
    ("eps", eps),
    ("true", true_),
    ("false", false_),
    ("nargin", nargin),
    ("nargout", nargout),
    ("error", error),
    ("warning", warning),
    ("rethrow", rethrow),
    ("lasterr", lasterr),
    ("feval", feval),
    ("func2str", func2str),
    ("str2func", str2func),
    ("arrayfun", arrayfun),
    ("isa", isa),
    ("class", class),
    ("exist", exist),
    ("isequal", isequal),
    ("isnumeric", isnumeric),
    ("isfloat", isnumeric),
    ("isreal", isnumeric_or_logical),
    ("ischar", ischar),
    ("islogical", islogical),
    ("isempty", isempty),
    ("isscalar", isscalar),
    ("isvector", isvector),
    ("isrow", isrow),
    ("iscolumn", iscolumn),
    ("ismatrix", ismatrix),
    ("disp", disp),
    ("display", display_),
    ("clc", clc),
    ("clear", clear),
    ("who", who),
    ("whos", whos),
    ("format", format),
    ("tic", tic),
    ("toc", toc),
    ("pause", pause),
    ("exit", exit),
    ("quit", exit),
];

fn constant(name: &str, args: &[Value], v: f64) -> Result<Vec<Value>> {
    let (r, c) = dims(name, args)?;
    one(Array::num(r, c, vec![v; r * c]))
}

fn pi(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    constant("pi", &args, std::f64::consts::PI)
}

fn inf(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    constant("Inf", &args, f64::INFINITY)
}

fn nan(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    constant("NaN", &args, f64::NAN)
}

// eps は 1 の次の数との差。eps(x) は x の次の数との差
fn eps(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    if let Some(Value::Array(a)) = args.first()
        && !is_text(&args[0])
    {
        let spacing = |x: f64| {
            let x = x.abs();
            if !x.is_finite() { f64::NAN } else { f64::from_bits(x.to_bits() + 1) - x }
        };
        return one(Array::num(a.rows, a.cols, a.data.iter().map(|&x| spacing(x)).collect()));
    }
    constant("eps", &args, f64::EPSILON)
}

fn logical_constant(name: &str, args: &[Value], b: bool) -> Result<Vec<Value>> {
    let (r, c) = dims(name, args)?;
    one(Array::new(Class::Logical, r, c, vec![if b { 1.0 } else { 0.0 }; r * c]))
}

fn true_(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    logical_constant("true", &args, true)
}

fn false_(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    logical_constant("false", &args, false)
}

fn nargin(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("nargin", &args, 0, 0)?;
    match interp.arg_counts() {
        Some((n, _)) => one(Array::scalar(n as f64)),
        None => bail!("nargin は関数の中でだけ使えます。", "nargin can only be used inside a function."),
    }
}

fn nargout(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("nargout", &args, 0, 0)?;
    match interp.arg_counts() {
        Some((_, n)) => one(Array::scalar(n as f64)),
        None => bail!("nargout は関数の中でだけ使えます。", "nargout can only be used inside a function."),
    }
}

// 'toolbox:name' のような識別子か
fn is_identifier(s: &str) -> bool {
    s.contains(':') && !s.starts_with(':') && !s.ends_with(':') && !s.chars().any(char::is_whitespace)
}

// error と warning の引数から、識別子と文を作る。引数が 1 つなら書式は使わない
fn message_of(args: &[Value], name: &str) -> Result<(String, String)> {
    arity(name, args, 1, usize::MAX)?;
    let first = text(&args[0], &tr!("{name} の文", "the message in {name}"))?;
    if args.len() >= 2 && is_identifier(&first) {
        let spec = text(&args[1], &tr!("{name} の文", "the message in {name}"))?;
        return Ok((first, super::strings::format(&spec, &args[2..])?));
    }
    if args.len() == 1 {
        return Ok((String::new(), first));
    }
    Ok((String::new(), super::strings::format(&first, &args[1..])?))
}

fn error(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    if let Some(Value::Exception(e)) = args.first() {
        return Err(Error::new(e.message.clone()).with_identifier(e.identifier.clone()));
    }
    let (identifier, message) = message_of(&args, "error")?;
    Err(Error::new(message).with_identifier(identifier))
}

fn warning(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    // warning('off', id) などの、警告の表示の切り替えは受け付けるだけ
    if let Some(first) = args.first()
        && is_text(first)
        && matches!(text(first, "")?.as_str(), "on" | "off" | "query")
    {
        return none();
    }
    let (_, message) = message_of(&args, "warning")?;
    interp.warn(message);
    none()
}

fn rethrow(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("rethrow", &args, 1, 1)?;
    match &args[0] {
        Value::Exception(e) => Err(Error::new(e.message.clone()).with_identifier(e.identifier.clone())),
        _ => bail!("rethrow には catch で受けたエラーの情報を渡してください。", "rethrow needs an error object caught with catch."),
    }
}

fn lasterr(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("lasterr", &args, 0, 0)?;
    one(Array::text(interp.last_error.as_ref().map_or("", |e| e.message.as_str())))
}

/// 関数ハンドルか関数の名前（文字列）を呼ぶ
pub(crate) fn call_function(interp: &mut Interp, f: &Value, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    match f {
        Value::Func(handle) => interp.call_handle(handle, args, nargout),
        _ if is_text(f) => {
            let name = text(f, pick("関数の名前", "the function name"))?;
            interp.call(&name, args, nargout)
        }
        _ => bail!("関数ハンドルか関数の名前を渡してください。", "Give a function handle or a function name."),
    }
}

/// 関数を呼んで、スカラーの数値を 1 つ受け取る（fzero、arrayfun など）
pub(crate) fn call_scalar(interp: &mut Interp, f: &Value, args: Vec<Value>, what: &str) -> Result<f64> {
    let values = call_function(interp, f, args, 1)?;
    let Some(value) = values.into_iter().next() else { bail!("{what}の関数が値を返しません。", "The function in {what} returns no value.") };
    let a = value.array()?;
    if a.numel() != 1 {
        bail!("{what}の関数はスカラーを返すようにしてください（{} の値を返しました）。", "The function in {what} must return a scalar (it returned a {} value).", a.size_text());
    }
    Ok(a.data[0])
}

fn feval(interp: &mut Interp, mut args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("feval", &args, 1, usize::MAX)?;
    let f = args.remove(0);
    call_function(interp, &f, args, nargout)
}

fn func2str(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("func2str", &args, 1, 1)?;
    match &args[0] {
        Value::Func(f) => one(Array::text(&f.text())),
        _ => bail!("func2str には関数ハンドルを渡してください。", "func2str needs a function handle."),
    }
}

fn str2func(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("str2func", &args, 1, 1)?;
    let s = text(&args[0], pick("str2func の引数", "the argument of str2func"))?;
    if s.trim_start().starts_with('@') {
        let program = parse(&s, &|_| false)?;
        if let [statement] = program.statements.as_slice()
            && let Stmt::Expr(expr) = &statement.stmt
        {
            return Ok(vec![interp.eval_expr(expr)?]);
        }
        bail!("str2func の「{s}」は無名関数として読めません。", "Cannot read '{s}' in str2func as an anonymous function.");
    }
    one_value(Value::Func(Arc::new(FuncHandle::Named { name: s.trim().to_string(), source: None })))
}

fn one_value(v: Value) -> Result<Vec<Value>> {
    Ok(vec![v])
}

// arrayfun(f, A, B, …)。要素ごとに f を呼び、スカラーの結果を A と同じ形に並べる
fn arrayfun(interp: &mut Interp, mut args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("arrayfun", &args, 2, usize::MAX)?;
    if args.len() >= 4 && is_text(&args[args.len() - 2]) {
        let option = text(&args[args.len() - 2], "")?;
        if option.eq_ignore_ascii_case("UniformOutput") {
            bail!("arrayfun の 'UniformOutput', false はセル配列を返すので使えません。", "'UniformOutput', false in arrayfun returns a cell array, which is not supported.");
        }
    }
    let f = args.remove(0);
    let arrays: Vec<Array> = args.into_iter().map(Value::into_array).collect::<Result<_>>()?;
    let (rows, cols) = (arrays[0].rows, arrays[0].cols);
    if arrays.iter().any(|a| a.rows != rows || a.cols != cols) {
        bail!("arrayfun に渡す配列は、すべて同じ大きさにしてください。", "All arrays given to arrayfun must have the same size.");
    }
    let outputs = nargout.max(1);
    let mut results: Vec<Vec<f64>> = vec![Vec::with_capacity(rows * cols); outputs];
    let mut classes = vec![Class::Double; outputs];
    for k in 0..rows * cols {
        interp.check_interrupt()?;
        let call_args = arrays.iter().map(|a| Array::new(a.class, 1, 1, vec![a.data[k]]).into()).collect();
        let values = call_function(interp, &f, call_args, outputs)?;
        if values.len() < outputs {
            bail!("arrayfun の関数が、求めた数の値を返しません。", "The function in arrayfun does not return the requested number of values.");
        }
        for (j, value) in values.into_iter().take(outputs).enumerate() {
            let a = value.array()?;
            if a.numel() != 1 {
                bail!("arrayfun の関数はスカラーを返すようにしてください（{} の値を返しました）。", "The function in arrayfun must return a scalar (it returned a {} value).", a.size_text());
            }
            classes[j] = a.class;
            results[j].push(a.data[0]);
        }
    }
    Ok(results.into_iter().zip(classes).map(|(data, class)| Array::new(class, rows, cols, data).into()).collect())
}

fn isa(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("isa", &args, 2, 2)?;
    let name = text(&args[1], pick("isa の型の名前", "the class name in isa"))?;
    let class = args[0].class_name();
    let result = match name.as_str() {
        "numeric" | "float" => class == "double",
        other => class == other,
    };
    one(Array::logical(result))
}

fn class(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("class", &args, 1, 1)?;
    one(Array::text(args[0].class_name()))
}

fn exist(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("exist", &args, 1, 2)?;
    let name = text(&args[0], pick("exist の名前", "the name in exist"))?;
    one(Array::scalar(f64::from(interp.exists(&name)?)))
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.rows == y.rows && x.cols == y.cols && x.data == y.data && (0..x.numel()).all(|i| x.im(i) == y.im(i))
        }
        (Value::Func(x), Value::Func(y)) => x.text() == y.text(),
        (Value::Exception(x), Value::Exception(y)) => x == y,
        (Value::Tf(x), Value::Tf(y)) => x == y,
        (Value::Record(x), Value::Record(y)) => x == y,
        _ => false,
    }
}

fn isequal(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("isequal", &args, 2, usize::MAX)?;
    one(Array::logical(args.windows(2).all(|w| values_equal(&w[0], &w[1]))))
}

fn class_is(args: &[Value], name: &str, f: impl Fn(&Value) -> bool) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    one(Array::logical(f(&args[0])))
}

fn isnumeric(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "isnumeric", |v| matches!(v, Value::Array(a) if a.class == Class::Double))
}

fn isnumeric_or_logical(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "isreal", |v| matches!(v, Value::Array(a) if !a.is_complex()))
}

fn ischar(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "ischar", is_text)
}

fn islogical(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "islogical", |v| matches!(v, Value::Array(a) if a.class == Class::Logical))
}

fn isempty(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "isempty", |v| matches!(v, Value::Array(a) if a.is_empty()))
}

fn isscalar(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "isscalar", |v| v.size() == (1, 1))
}

fn isvector(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "isvector", |v| {
        let (r, c) = v.size();
        (r == 1 || c == 1) && r * c >= 1
    })
}

fn isrow(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "isrow", |v| v.size().0 == 1)
}

fn iscolumn(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "iscolumn", |v| v.size().1 == 1)
}

fn ismatrix(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    class_is(&args, "ismatrix", |_| true)
}

fn disp(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("disp", &args, 1, 1)?;
    let text = display::disp(&args[0], interp.format);
    interp.print(text);
    none()
}

fn display_(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("display", &args, 1, 1)?;
    let text = display::named("ans", &args[0], interp.format);
    interp.print(text);
    none()
}

fn clc(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("clc", &args, 0, 0)?;
    interp.clear_output();
    interp.clear_console = true;
    none()
}

fn clear(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let names = texts("clear", &args)?;
    if names.iter().any(|n| n == "functions" || n == "all") {
        interp.forget_files();
    }
    let names: Vec<String> = names.into_iter().filter(|n| !matches!(n.as_str(), "all" | "variables" | "functions")).collect();
    if names.is_empty() && !args.is_empty() {
        interp.clear_vars(&[]);
        return none();
    }
    interp.clear_vars(&names);
    none()
}

fn who(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("who", &args, 0, 0)?;
    let names: Vec<String> = interp.var_list().into_iter().map(|(name, _)| name).collect();
    if !names.is_empty() {
        interp.print(tr!("変数:\n\n{}\n\n", "Your variables are:\n\n{}\n\n", names.join("  ")));
    }
    none()
}

// 値の大きさ（バイト）。伝達関数は係数とサンプル時間、構造体はフィールドの合計
fn value_bytes(value: &Value) -> usize {
    match value {
        Value::Array(a) => {
            let element = if a.class == Class::Double { 8 } else if a.class == Class::Char { 2 } else { 1 };
            a.numel() * element * if a.is_complex() { 2 } else { 1 }
        }
        Value::Tf(tf) => 8 * (tf.num.len() + tf.den.len() + 1),
        Value::Record(r) => r.fields.iter().map(|(_, v)| value_bytes(v)).sum(),
        Value::Func(_) | Value::Exception(_) => 0,
    }
}

fn whos(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("whos", &args, 0, 0)?;
    let vars = interp.var_list();
    if vars.is_empty() {
        return none();
    }
    let width = vars.iter().map(|(n, _)| n.chars().count()).max().unwrap_or(4).max(4) + 2;
    let mut s = format!("  {:<width$}{:<12}{:>10}  {}\n\n", pick("名前", "Name"), pick("大きさ", "Size"), pick("バイト", "Bytes"), pick("型", "Class"));
    for (name, value) in vars {
        let bytes = value_bytes(&value);
        s.push_str(&format!("  {name:<width$}{:<12}{bytes:>10}  {}\n", value.size_text(), value.class_name()));
    }
    s.push('\n');
    interp.print(s);
    none()
}

fn format(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let options = texts("format", &args)?;
    if options.is_empty() {
        interp.format = Default::default();
    }
    for option in options {
        match option.to_lowercase().as_str() {
            "short" => interp.format.long = false,
            "long" => interp.format.long = true,
            "compact" => interp.format.compact = true,
            "loose" => interp.format.compact = false,
            _ => bail!("format の「{option}」は使えません（short、long、compact、loose）。", "Unknown option '{option}' for format (short, long, compact, loose)."),
        }
    }
    none()
}

fn tic(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("tic", &args, 0, 0)?;
    interp.tic = Some(Instant::now());
    none()
}

fn toc(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("toc", &args, 0, 0)?;
    let Some(start) = interp.tic else { bail!("toc の前に tic を実行してください。", "Run tic before toc.") };
    let seconds = start.elapsed().as_secs_f64();
    if nargout > 0 {
        return one(Array::scalar(seconds));
    }
    interp.print(tr!("経過時間は {seconds:.6} 秒です。\n", "Elapsed time is {seconds:.6} seconds.\n"));
    none()
}

// exit、quit。後ろの文は実行せず、画面にアプリの終了を頼む（保存していない文書があれば、画面が確かめる）。
// exit(code)、exit force などの引数は受け付けるだけ
fn exit(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("exit", &args, 0, 2)?;
    Err(Error::exit())
}

fn pause(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("pause", &args, 0, 1)?;
    let Some(arg) = args.first() else {
        bail!("pause には秒数を指定してください（キーの入力を待つ pause はまだ使えません）。", "Give pause a number of seconds (pause without arguments, which waits for a key, is not supported yet).");
    };
    if is_text(arg) {
        // pause('on') などは受け付けるだけ
        return none();
    }
    let seconds = number(array(&args, 0)?, pick("pause の秒数", "the pause duration"))?;
    // 待つ前に図を描き直す（MATLAB と同じ。アニメーションに使う）
    interp.flush_figures();
    let deadline = Instant::now() + Duration::from_secs_f64(seconds.clamp(0.0, 1e6));
    // 中断の合図を確かめながら待つ
    while Instant::now() < deadline {
        interp.check_interrupt()?;
        interp.maybe_flush();
        std::thread::sleep((deadline - Instant::now()).min(Duration::from_millis(20)));
    }
    none()
}
