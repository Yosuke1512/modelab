// 値。数値・論理値・文字は 2 次元の行列で、要素は列優先で並べて持つ（MATLAB と同じ）。
// ほかに関数ハンドルと、エラーの情報（catch err の err）がある。値は Arc で持ち、複製を安くする。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::ast::{AnonFn, Block, Function};
use crate::error::{Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Double,
    Logical,
    // 要素は文字のコードポイント
    Char,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Double => "double",
            Class::Logical => "logical",
            Class::Char => "char",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Array {
    pub class: Class,
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>,
}

impl Array {
    pub fn new(class: Class, rows: usize, cols: usize, data: Vec<f64>) -> Self {
        debug_assert_eq!(rows * cols, data.len());
        Self { class, rows, cols, data }
    }

    pub fn num(rows: usize, cols: usize, data: Vec<f64>) -> Self {
        Self::new(Class::Double, rows, cols, data)
    }

    pub fn scalar(v: f64) -> Self {
        Self::num(1, 1, vec![v])
    }

    pub fn logical(b: bool) -> Self {
        Self::new(Class::Logical, 1, 1, vec![if b { 1.0 } else { 0.0 }])
    }

    pub fn empty() -> Self {
        Self::num(0, 0, Vec::new())
    }

    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self::num(rows, cols, vec![0.0; rows * cols])
    }

    pub fn row(data: Vec<f64>) -> Self {
        let n = data.len();
        Self::num(1, n, data)
    }

    pub fn text(s: &str) -> Self {
        let data: Vec<f64> = s.chars().map(|c| f64::from(c as u32)).collect();
        if data.is_empty() {
            return Self::new(Class::Char, 0, 0, data);
        }
        let n = data.len();
        Self::new(Class::Char, 1, n, data)
    }

    pub fn numel(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn is_scalar(&self) -> bool {
        self.rows == 1 && self.cols == 1
    }

    pub fn is_vector(&self) -> bool {
        self.rows == 1 || self.cols == 1
    }

    pub fn is_square(&self) -> bool {
        self.rows == self.cols
    }

    pub fn get(&self, r: usize, c: usize) -> f64 {
        self.data[c * self.rows + r]
    }

    pub fn size_text(&self) -> String {
        format!("{}×{}", self.rows, self.cols)
    }

    pub fn row_text(&self, r: usize) -> String {
        (0..self.cols).map(|c| char::from_u32(self.get(r, c) as u32).unwrap_or('\u{FFFD}')).collect()
    }

    /// 文字の行列を文字列にする（複数行なら改行でつなぐ）
    pub fn to_text(&self) -> String {
        (0..self.rows).map(|r| self.row_text(r)).collect::<Vec<_>>().join("\n")
    }

    pub fn with_class(mut self, class: Class) -> Self {
        self.class = class;
        self
    }

    pub fn transpose(&self) -> Self {
        let mut data = Vec::with_capacity(self.numel());
        for r in 0..self.rows {
            for c in 0..self.cols {
                data.push(self.get(r, c));
            }
        }
        Self::new(self.class, self.cols, self.rows, data)
    }
}

/// 関数ハンドル
#[derive(Debug, Clone, PartialEq)]
pub enum FuncHandle {
    // @sin。source は作ったときの入力（その入力のローカル関数を先に探す）
    Named { name: String, source: Option<Arc<Source>> },
    // @(x) x.^2 + a。captured は作ったときの変数の値（a など）
    Anonymous { def: Arc<AnonFn>, captured: BTreeMap<String, Value>, source: Arc<Source> },
}

impl FuncHandle {
    pub fn text(&self) -> String {
        match self {
            FuncHandle::Named { name, .. } => format!("@{name}"),
            FuncHandle::Anonymous { def, .. } => def.text.clone(),
        }
    }
}

/// エラーの情報（try … catch err の err）
#[derive(Debug, Clone, PartialEq)]
pub struct Exception {
    pub identifier: String,
    pub message: String,
}

/// コードの出どころ（コンソールの入力かファイル）。エラーの場所と、ローカル関数を探すのに使う
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub file: Option<PathBuf>,
    pub text: String,
    pub statements: Block,
    pub functions: Vec<Arc<Function>>,
    pub function_file: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Array(Arc<Array>),
    Func(Arc<FuncHandle>),
    Exception(Arc<Exception>),
}

impl From<Array> for Value {
    fn from(a: Array) -> Self {
        Value::Array(Arc::new(a))
    }
}

impl Value {
    pub fn array(&self) -> Result<&Array> {
        match self {
            Value::Array(a) => Ok(a),
            other => bail!("{}は数値や文字として使えません。", other.describe()),
        }
    }

    pub fn into_array(self) -> Result<Array> {
        match self {
            Value::Array(a) => Ok(Arc::unwrap_or_clone(a)),
            other => bail!("{}は数値や文字として使えません。", other.describe()),
        }
    }

    pub fn class_name(&self) -> &'static str {
        match self {
            Value::Array(a) => a.class.name(),
            Value::Func(_) => "function_handle",
            Value::Exception(_) => "MException",
        }
    }

    pub fn size(&self) -> (usize, usize) {
        match self {
            Value::Array(a) => (a.rows, a.cols),
            _ => (1, 1),
        }
    }

    pub fn size_text(&self) -> String {
        let (r, c) = self.size();
        format!("{r}×{c}")
    }

    fn describe(&self) -> &'static str {
        match self {
            Value::Array(_) => "行列",
            Value::Func(_) => "関数ハンドル",
            Value::Exception(_) => "エラーの情報（MException）",
        }
    }
}
