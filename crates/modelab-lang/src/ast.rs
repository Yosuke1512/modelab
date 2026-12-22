// 構文木

use std::sync::Arc;

use crate::error::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    // 虚数の数値（2i）
    Imag(f64),
    Str(String),
    Ident(String),
    // A(:) の「:」
    Colon,
    // 添字の中の end
    End,
    // [~, i] = max(v) の「~」
    Tilde,
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Postfix(PostOp, Box<Expr>),
    // 始め、刻み（なければ 1）、終わり
    Range(Box<Expr>, Option<Box<Expr>>, Box<Expr>),
    // 行ごとの要素
    Matrix(Vec<Vec<Expr>>),
    // f(x) か A(i, j)。どちらかは実行時に、名前が変数かどうかで決める
    Apply(Box<Expr>, Vec<Expr>),
    // err.message（エラーの情報のフィールドだけを読める）
    Field(Box<Expr>, String),
    // @(x) x.^2
    AnonFn(Arc<AnonFn>),
    // @sin
    FuncRef(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnonFn {
    pub params: Vec<String>,
    pub body: Expr,
    // 表示用の、書いたとおりの文字（@(x) x.^2）
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Plus,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    LeftDiv,
    ElemMul,
    ElemDiv,
    ElemLeftDiv,
    Pow,
    ElemPow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    AndAnd,
    OrOr,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::LeftDiv => "\\",
            BinOp::ElemMul => ".*",
            BinOp::ElemDiv => "./",
            BinOp::ElemLeftDiv => ".\\",
            BinOp::Pow => "^",
            BinOp::ElemPow => ".^",
            BinOp::Eq => "==",
            BinOp::Ne => "~=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&",
            BinOp::Or => "|",
            BinOp::AndAnd => "&&",
            BinOp::OrOr => "||",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostOp {
    // .'
    Transpose,
    // '（共役転置）
    CTranspose,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LValue {
    Var(String),
    Index(String, Vec<Expr>),
}

pub type Block = Vec<Statement>;

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Assign(LValue, Expr),
    // [a, ~, c] = f(x)。None は「~」（受けない出力）
    MultiAssign(Vec<Option<String>>, Expr),
    // format long の形
    Command(String, Vec<String>),
    If { branches: Vec<(Expr, Block)>, otherwise: Option<Block> },
    For { var: String, iter: Expr, body: Block },
    While { cond: Expr, body: Block },
    // case {2, 3} のように、1 つの case に候補を並べられる
    Switch { subject: Expr, cases: Vec<(Vec<Expr>, Block)>, otherwise: Option<Block> },
    Try { body: Block, var: Option<String>, catch: Block },
    Break,
    Continue,
    Return,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub stmt: Stmt,
    pub span: Span,
    // 結果を表示するか（「;」で終わっていなければ表示する）
    pub display: bool,
}

/// function [y1, y2] = name(x1, x2) … end
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    // 「~」は受けない引数
    pub params: Vec<String>,
    pub outputs: Vec<String>,
    pub body: Block,
    pub span: Span,
}

/// 1 つの入力（コンソールの入力か、ファイル）を読んだもの
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    pub statements: Block,
    pub functions: Vec<Arc<Function>>,
    // 先頭が function で始まる（関数ファイル）
    pub function_file: bool,
}
