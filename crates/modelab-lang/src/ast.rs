// 構文木

use crate::error::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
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
    // '（実数だけなので、今は .' と同じ）
    CTranspose,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LValue {
    Var(String),
    Index(String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Assign(LValue, Expr),
    // [a, ~, c] = f(x)。None は「~」（受けない出力）
    MultiAssign(Vec<Option<String>>, Expr),
    // format long の形
    Command(String, Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub stmt: Stmt,
    pub span: Span,
    // 結果を表示するか（「;」で終わっていなければ表示する）
    pub display: bool,
}
