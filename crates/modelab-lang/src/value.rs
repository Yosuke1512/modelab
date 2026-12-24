// 値。数値・論理値・文字は 2 次元の行列で、要素は列優先で並べて持つ（MATLAB と同じ）。
// ほかに関数ハンドル、エラーの情報（catch err の err）、伝達関数、読むだけの構造体がある。値は Arc で持ち、複製を安くする。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::ast::{AnonFn, Block, Function};
use crate::control::Tf;
use crate::error::{Result, bail};
use crate::lang::pick;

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

/// 数値・論理値・文字の行列。複素数の行列は、虚部を imag に持つ（虚部がすべて 0 なら None にする）
#[derive(Debug, Clone, PartialEq)]
pub struct Array {
    pub class: Class,
    pub rows: usize,
    pub cols: usize,
    // 実部（文字ならコードポイント）
    pub data: Vec<f64>,
    // 虚部（複素数のときだけ）
    pub imag: Option<Vec<f64>>,
}

pub type C64 = num_complex::Complex<f64>;

impl Array {
    pub fn new(class: Class, rows: usize, cols: usize, data: Vec<f64>) -> Self {
        debug_assert_eq!(rows * cols, data.len());
        Self { class, rows, cols, data, imag: None }
    }

    pub fn num(rows: usize, cols: usize, data: Vec<f64>) -> Self {
        Self::new(Class::Double, rows, cols, data)
    }

    /// 複素数の行列。虚部がすべて 0 なら実数の行列にする
    pub fn complex(rows: usize, cols: usize, re: Vec<f64>, im: Vec<f64>) -> Self {
        debug_assert_eq!(re.len(), im.len());
        Self { class: Class::Double, rows, cols, data: re, imag: Some(im) }.simplify()
    }

    pub fn from_complex(rows: usize, cols: usize, values: impl IntoIterator<Item = C64>) -> Self {
        let (re, im): (Vec<f64>, Vec<f64>) = values.into_iter().map(|z| (z.re, z.im)).unzip();
        Self::complex(rows, cols, re, im)
    }

    pub fn scalar(v: f64) -> Self {
        Self::num(1, 1, vec![v])
    }

    pub fn complex_scalar(z: C64) -> Self {
        Self::complex(1, 1, vec![z.re], vec![z.im])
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

    pub fn is_complex(&self) -> bool {
        self.imag.is_some()
    }

    pub fn get(&self, r: usize, c: usize) -> f64 {
        self.data[c * self.rows + r]
    }

    /// i 番目（列優先）の要素の虚部
    pub fn im(&self, i: usize) -> f64 {
        self.imag.as_ref().map_or(0.0, |im| im[i])
    }

    /// i 番目（列優先）の要素を複素数として
    pub fn c(&self, i: usize) -> C64 {
        C64::new(self.data[i], self.im(i))
    }

    pub fn get_c(&self, r: usize, c: usize) -> C64 {
        self.c(c * self.rows + r)
    }

    /// 要素を複素数として並べたもの
    pub fn complex_values(&self) -> Vec<C64> {
        (0..self.numel()).map(|i| self.c(i)).collect()
    }

    /// 虚部がすべて 0 なら、虚部を捨てる
    pub fn simplify(mut self) -> Self {
        if self.imag.as_ref().is_some_and(|im| im.iter().all(|&x| x == 0.0)) {
            self.imag = None;
        }
        self
    }

    /// 虚部を 0 で用意する（複素数を代入する前に）
    pub fn make_complex(&mut self) {
        if self.imag.is_none() {
            self.imag = Some(vec![0.0; self.numel()]);
        }
    }

    pub fn real_part(&self) -> Array {
        Array::new(self.class, self.rows, self.cols, self.data.clone())
    }

    /// 線形の位置 idx（列優先）の要素を集めて、rows×cols の行列にする（型と虚部は保つ）
    pub fn gather(&self, rows: usize, cols: usize, idx: &[usize]) -> Array {
        debug_assert_eq!(rows * cols, idx.len());
        let data = idx.iter().map(|&i| self.data[i]).collect();
        let imag = self.imag.as_ref().map(|im| idx.iter().map(|&i| im[i]).collect());
        Array { class: self.class, rows, cols, data, imag }.simplify()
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

    fn transposed_index(&self) -> Vec<usize> {
        let mut idx = Vec::with_capacity(self.numel());
        for r in 0..self.rows {
            for c in 0..self.cols {
                idx.push(c * self.rows + r);
            }
        }
        idx
    }

    /// 転置（.'）
    pub fn transpose(&self) -> Self {
        self.gather(self.cols, self.rows, &self.transposed_index())
    }

    /// 共役転置（'）
    pub fn ctranspose(&self) -> Self {
        let mut t = self.transpose();
        if let Some(im) = &mut t.imag {
            im.iter_mut().for_each(|x| *x = -*x);
        }
        t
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

/// 読むだけの構造体（stepinfo の結果や、MAT ファイルの構造体）。フィールドは並びを保つ
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub fields: Vec<(String, Value)>,
}

impl Record {
    pub fn new(fields: Vec<(&str, Value)>) -> Self {
        Self { fields: fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Array(Arc<Array>),
    Func(Arc<FuncHandle>),
    Exception(Arc<Exception>),
    Tf(Arc<Tf>),
    Record(Arc<Record>),
}

impl From<Tf> for Value {
    fn from(tf: Tf) -> Self {
        Value::Tf(Arc::new(tf))
    }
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
            other => bail!("{}は数値や文字として使えません。", "Cannot use {} as a number or text.", other.describe()),
        }
    }

    pub fn into_array(self) -> Result<Array> {
        match self {
            Value::Array(a) => Ok(Arc::unwrap_or_clone(a)),
            other => bail!("{}は数値や文字として使えません。", "Cannot use {} as a number or text.", other.describe()),
        }
    }

    pub fn class_name(&self) -> &'static str {
        match self {
            Value::Array(a) => a.class.name(),
            Value::Func(_) => "function_handle",
            Value::Exception(_) => "MException",
            Value::Tf(_) => "tf",
            Value::Record(_) => "struct",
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
            Value::Array(_) => pick("行列", "a matrix"),
            Value::Func(_) => pick("関数ハンドル", "a function handle"),
            Value::Exception(_) => pick("エラーの情報（MException）", "an error object (MException)"),
            Value::Tf(_) => pick("伝達関数", "a transfer function"),
            Value::Record(_) => pick("構造体", "a struct"),
        }
    }
}
