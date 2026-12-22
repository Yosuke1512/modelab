// 評価器。ワークスペース（変数）と図を持ち、入力を文ごとに実行する。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::ast::{BinOp, Expr, LValue, Statement, Stmt};
use crate::builtins;
use crate::display::{self, Format};
use crate::error::{Error, Result, bail};
use crate::figure::{Figure, FigureEvent, Figures};
use crate::index::{self, Sub};
use crate::ops;
use crate::parser::parse;
use crate::value::{Array, Class, Value};

/// コンソールに出すもの
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "text", rename_all = "camelCase")]
pub enum Output {
    Text(String),
    Warning(String),
}

/// 1 回の入力を実行した結果
#[derive(Debug, Clone, PartialEq)]
pub struct EvalOutcome {
    pub output: Vec<Output>,
    // エラーで止まったとき、その内容（エラーの前の文は実行してある）
    pub error: Option<Error>,
    // clc を実行した
    pub clear_console: bool,
    // 変わった図（図ごとに最後の出来事だけ）
    pub figures: Vec<FigureEvent>,
}

/// 変数ブラウザの 1 行
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VarInfo {
    pub name: String,
    pub class: String,
    pub size: String,
    pub value: String,
}

#[derive(Debug, Default)]
pub struct Interp {
    vars: BTreeMap<String, Value>,
    pub(crate) format: Format,
    pub(crate) figures: Figures,
    pub(crate) rng: Rng,
    out: Vec<Output>,
    pub(crate) clear_console: bool,
    pub(crate) figure_events: Vec<FigureEvent>,
    // 添字の中の end の値（入れ子の添字ごと）
    end_stack: Vec<usize>,
}

impl Interp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn eval(&mut self, src: &str) -> EvalOutcome {
        let result = self.run(src);
        let mut figures: BTreeMap<u32, FigureEvent> = BTreeMap::new();
        for event in std::mem::take(&mut self.figure_events) {
            figures.insert(event.id(), event);
        }
        EvalOutcome {
            output: std::mem::take(&mut self.out),
            error: result.err(),
            clear_console: std::mem::take(&mut self.clear_console),
            figures: figures.into_values().collect(),
        }
    }

    fn run(&mut self, src: &str) -> Result<()> {
        let program = {
            let vars = &self.vars;
            parse(src, &|name| vars.contains_key(name))?
        };
        for statement in &program {
            self.exec(statement).map_err(|e| e.or_span(statement.span))?;
        }
        Ok(())
    }

    pub fn variables(&self) -> Vec<VarInfo> {
        self.vars
            .iter()
            .map(|(name, v)| {
                let a = v.array();
                VarInfo { name: name.clone(), class: v.class_name().into(), size: a.size_text(), value: display::preview(a) }
            })
            .collect()
    }

    pub fn variable(&self, name: &str) -> Option<&Value> {
        self.vars.get(name)
    }

    pub fn figure(&self, id: u32) -> Option<&Figure> {
        self.figures.get(id)
    }

    /// 画面で図のウィンドウを閉じたとき
    pub fn close_figure(&mut self, id: u32) {
        self.figures.close(id);
    }

    pub(crate) fn print(&mut self, text: impl Into<String>) {
        let text = text.into();
        match self.out.last_mut() {
            Some(Output::Text(last)) => last.push_str(&text),
            _ => self.out.push(Output::Text(text)),
        }
    }

    pub(crate) fn warn(&mut self, message: impl Into<String>) {
        self.out.push(Output::Warning(format!("警告: {}\n", message.into())));
    }

    pub(crate) fn clear_output(&mut self) {
        self.out.clear();
    }

    pub(crate) fn clear_vars(&mut self, names: &[String]) {
        if names.is_empty() {
            self.vars.clear();
        }
        for name in names {
            self.vars.remove(name);
        }
    }

    pub(crate) fn var_names(&self) -> Vec<String> {
        self.vars.keys().cloned().collect()
    }

    fn show(&mut self, name: &str, value: &Value) {
        let text = display::named(name, value, self.format);
        self.print(text);
    }

    fn set_result(&mut self, values: Vec<Value>, display: bool) {
        if let Some(v) = values.into_iter().next() {
            if display {
                self.show("ans", &v);
            }
            self.vars.insert("ans".into(), v);
        }
    }

    fn exec(&mut self, st: &Statement) -> Result<()> {
        match &st.stmt {
            Stmt::Expr(Expr::Ident(name)) if self.vars.contains_key(name) => {
                if st.display {
                    let value = self.vars[name].clone();
                    self.show(name, &value);
                }
            }
            Stmt::Expr(expr) => {
                let values = self.eval_nargout(expr, 0)?;
                self.set_result(values, st.display);
            }
            Stmt::Command(name, args) => {
                let args = args.iter().map(|a| Value::from(Array::text(a))).collect();
                let values = self.call(name, args, 0)?;
                self.set_result(values, st.display);
            }
            Stmt::Assign(LValue::Var(name), rhs) => {
                let value = self.eval_expr(rhs)?;
                self.assign(name, value, st.display);
            }
            Stmt::Assign(LValue::Index(name, args), rhs) => {
                let rhs = self.eval_expr(rhs)?.into_array();
                let current = self.vars.get(name).map(|v| v.array().clone());
                let size = current.as_ref().map_or((0, 0), |a| (a.rows, a.cols));
                let subs = self.subscripts(args, size)?;
                let value = index::assign(current, &subs, rhs)?;
                self.assign(name, value.into(), st.display);
            }
            Stmt::MultiAssign(names, rhs) => {
                let values = self.eval_nargout(rhs, names.len())?;
                if values.len() < names.len() {
                    bail!("出力の数が多すぎます（{} 個を受けようとしましたが、{} 個しか返りません）。", names.len(), values.len());
                }
                for (name, value) in names.iter().zip(values) {
                    if let Some(name) = name {
                        self.assign(name, value, st.display);
                    }
                }
            }
        }
        Ok(())
    }

    fn assign(&mut self, name: &str, value: Value, display: bool) {
        if display {
            self.show(name, &value);
        }
        self.vars.insert(name.to_string(), value);
    }

    // 関数の呼び出しなら、出力を nargout 個求める（0 なら、返す値があれば 1 個）
    fn eval_nargout(&mut self, expr: &Expr, nargout: usize) -> Result<Vec<Value>> {
        match expr {
            Expr::Ident(name) if !self.vars.contains_key(name) => self.call(name, Vec::new(), nargout),
            Expr::Apply(base, args) => match &**base {
                Expr::Ident(name) if !self.vars.contains_key(name) => {
                    let args = self.eval_args(args)?;
                    self.call(name, args, nargout)
                }
                _ => Ok(vec![self.eval_expr(expr)?]),
            },
            _ => Ok(vec![self.eval_expr(expr)?]),
        }
    }

    fn eval_args(&mut self, args: &[Expr]) -> Result<Vec<Value>> {
        args.iter()
            .map(|arg| match arg {
                Expr::Colon => Ok(Array::text(":").into()),
                _ => self.eval_expr(arg),
            })
            .collect()
    }

    fn call(&mut self, name: &str, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
        match builtins::call(self, name, args, nargout) {
            Some(result) => result,
            None => bail!("変数または関数「{name}」が定義されていません。"),
        }
    }

    fn call_single(&mut self, name: &str, args: Vec<Value>) -> Result<Value> {
        match self.call(name, args, 1)?.into_iter().next() {
            Some(v) => Ok(v),
            None => bail!("関数「{name}」は値を返しません。"),
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value> {
        Ok(match expr {
            Expr::Num(v) => Array::scalar(*v).into(),
            Expr::Str(s) => Array::text(s).into(),
            Expr::Ident(name) => match self.vars.get(name) {
                Some(v) => v.clone(),
                None => return self.call_single(name, Vec::new()),
            },
            Expr::Colon => bail!("「:」だけの添字は、添字の中でだけ使えます。"),
            Expr::End => match self.end_stack.last() {
                Some(&n) => Array::scalar(n as f64).into(),
                None => bail!("「end」は変数の添字の中でだけ使えます。"),
            },
            Expr::Tilde => bail!("「~」は、受けない出力の印として、代入の左辺でだけ使えます。"),
            Expr::Unary(op, a) => {
                let a = self.eval_expr(a)?.into_array();
                ops::unary(*op, &a)?.into()
            }
            Expr::Binary(op @ (BinOp::AndAnd | BinOp::OrOr), a, b) => {
                let lhs = ops::scalar_truth(self.eval_expr(a)?.array(), *op)?;
                // 左辺だけで決まれば、右辺は評価しない
                let result = match (op, lhs) {
                    (BinOp::AndAnd, false) => false,
                    (BinOp::OrOr, true) => true,
                    _ => ops::scalar_truth(self.eval_expr(b)?.array(), *op)?,
                };
                Array::logical(result).into()
            }
            Expr::Binary(op, a, b) => {
                let a = self.eval_expr(a)?.into_array();
                let b = self.eval_expr(b)?.into_array();
                let mut warnings = Vec::new();
                let result = ops::binary(*op, &a, &b, &mut warnings)?;
                for w in warnings {
                    self.warn(w);
                }
                result.into()
            }
            Expr::Postfix(_, a) => self.eval_expr(a)?.into_array().transpose().into(),
            Expr::Range(start, step, stop) => {
                let start = self.range_operand(start)?;
                let step = match step {
                    Some(step) => self.range_operand(step)?,
                    None => Some(1.0),
                };
                let stop = self.range_operand(stop)?;
                match (start, step, stop) {
                    (Some(a), Some(s), Some(b)) => ops::range(a, s, b).into(),
                    _ => Array::num(1, 0, Vec::new()).into(),
                }
            }
            Expr::Matrix(rows) => self.matrix(rows)?.into(),
            Expr::Apply(base, args) => {
                let Expr::Ident(name) = &**base else { bail!("添字は変数の名前の後ろにだけ付けられます。") };
                match self.vars.get(name) {
                    Some(v) => {
                        let a = v.array().clone();
                        let subs = self.subscripts(args, (a.rows, a.cols))?;
                        index::read(&a, &subs)?.into()
                    }
                    None => {
                        let args = self.eval_args(args)?;
                        return self.call_single(name, args);
                    }
                }
            }
        })
    }

    // 範囲の両端と刻み。空なら None（結果は空の範囲）。行列なら先頭の要素を使う（MATLAB と同じ）
    fn range_operand(&mut self, expr: &Expr) -> Result<Option<f64>> {
        Ok(self.eval_expr(expr)?.array().data.first().copied())
    }

    fn subscripts(&mut self, args: &[Expr], (rows, cols): (usize, usize)) -> Result<Vec<Sub>> {
        let n = args.len();
        let mut subs = Vec::with_capacity(n);
        for (k, arg) in args.iter().enumerate() {
            if let Expr::Colon = arg {
                subs.push(Sub::All);
                continue;
            }
            let end = match (n, k) {
                (1, _) => rows * cols,
                (_, 0) => rows,
                (_, 1) => cols,
                _ => 1,
            };
            self.end_stack.push(end);
            let value = self.eval_expr(arg);
            self.end_stack.pop();
            subs.push(index::to_sub(value?.array())?);
        }
        Ok(subs)
    }

    fn matrix(&mut self, rows: &[Vec<Expr>]) -> Result<Array> {
        let mut stacked = Vec::with_capacity(rows.len());
        for row in rows {
            let items = row.iter().map(|e| Ok(self.eval_expr(e)?.into_array())).collect::<Result<Vec<_>>>()?;
            stacked.push(concat_h(items)?);
        }
        concat_v(stacked)
    }
}

// 連結の結果の型。文字が混ざれば文字、すべて論理値なら論理値、ほかは数値
fn concat_class(items: &[Array]) -> Class {
    if items.iter().any(|a| a.class == Class::Char) {
        Class::Char
    } else if !items.is_empty() && items.iter().all(|a| a.class == Class::Logical) {
        Class::Logical
    } else {
        Class::Double
    }
}

fn concat_h(items: Vec<Array>) -> Result<Array> {
    let class = concat_class(&items);
    let items: Vec<Array> = items.into_iter().filter(|a| !a.is_empty()).collect();
    let Some(first) = items.first() else { return Ok(Array::empty()) };
    let rows = first.rows;
    if let Some(bad) = items.iter().find(|a| a.rows != rows) {
        bail!("横に並べる行列の行の数が合いません（{} と {}）。", first.size_text(), bad.size_text());
    }
    let cols = items.iter().map(|a| a.cols).sum();
    let data = items.into_iter().flat_map(|a| a.data).collect();
    Ok(Array::new(class, rows, cols, data))
}

fn concat_v(items: Vec<Array>) -> Result<Array> {
    let class = concat_class(&items);
    let items: Vec<Array> = items.into_iter().filter(|a| !a.is_empty()).collect();
    let Some(first) = items.first() else { return Ok(Array::empty()) };
    if items.len() == 1 {
        return Ok(items.into_iter().next().expect("1 つある").with_class(class));
    }
    let cols = first.cols;
    if let Some(bad) = items.iter().find(|a| a.cols != cols) {
        bail!("縦に並べる行列の列の数が合いません（{} と {}）。", first.size_text(), bad.size_text());
    }
    let rows: usize = items.iter().map(|a| a.rows).sum();
    let mut data = Vec::with_capacity(rows * cols);
    for c in 0..cols {
        for a in &items {
            data.extend_from_slice(&a.data[c * a.rows..(c + 1) * a.rows]);
        }
    }
    Ok(Array::new(class, rows, cols, data))
}

/// 乱数（splitmix64）。rand の結果は MATLAB とは一致しない
#[derive(Debug)]
pub struct Rng(u64);

impl Default for Rng {
    fn default() -> Self {
        Self(0x853C_49E6_748F_EA9B)
    }
}

impl Rng {
    pub fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // (0, 1) の一様乱数
        ((z >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }
}
