// 構文解析。演算子の優先順位は MATLAB と同じ。低い順に
//   ||  &&  |  &  比較（< <= > >= == ~=）  :  + -  * / \ .* ./ .\  単項（+ - ~）  ^ .^ と転置
// 単項のマイナスは ^ より低い（-2^2 は -4）。^ は左結合（2^3^2 は 64）。
//
// 1 つの入力は、文の並びと関数の定義（function … end）からなる。関数の end は省略できる
// （次の function か入力の終わりまでが本体）。

use std::sync::Arc;

use crate::ast::{AnonFn, BinOp, Block, Expr, Function, LValue, PostOp, Program, Statement, Stmt, UnOp};
use crate::error::{Error, Result, Span};
use crate::lexer::{Tok, Token, tokenize};
use crate::lang::pick;
use crate::tr;

/// is_variable: その名前が変数かどうか（コマンド形式の判定に使う）
pub fn parse(src: &str, is_variable: &dyn Fn(&str) -> bool) -> Result<Program> {
    let toks = tokenize(src, is_variable)?;
    Parser { src, toks, pos: 0, index_depth: 0, loop_depth: 0 }.program()
}

struct Parser<'a> {
    src: &'a str,
    toks: Vec<Token>,
    pos: usize,
    // 添字（かっこ）の中にいる深さ。end を使えるか
    index_depth: usize,
    // ループの中にいる深さ。break と continue を使えるか
    loop_depth: usize,
}

fn describe(tok: &Tok) -> String {
    let symbol = match tok {
        Tok::Eof => return pick("入力の終わり", "the end of input").into(),
        Tok::Newline => return pick("改行", "a newline").into(),
        Tok::Num(_) | Tok::Imag(_) => return pick("数値", "a number").into(),
        Tok::Str(_) => return pick("文字列", "a string").into(),
        Tok::Ident(name) => return tr!("「{name}」", "'{name}'"),
        Tok::Keyword(word) => return tr!("「{word}」", "'{word}'"),
        Tok::CommandArgs(_) => return pick("コマンドの引数", "command arguments").into(),
        Tok::End => "end",
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Slash => "/",
        Tok::Backslash => "\\",
        Tok::Caret => "^",
        Tok::DotStar => ".*",
        Tok::DotSlash => "./",
        Tok::DotBackslash => ".\\",
        Tok::DotCaret => ".^",
        Tok::Quote => "'",
        Tok::DotQuote => ".'",
        Tok::EqEq => "==",
        Tok::NotEq => "~=",
        Tok::Lt => "<",
        Tok::Le => "<=",
        Tok::Gt => ">",
        Tok::Ge => ">=",
        Tok::Amp => "&",
        Tok::Bar => "|",
        Tok::AmpAmp => "&&",
        Tok::BarBar => "||",
        Tok::Tilde => "~",
        Tok::Assign => "=",
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBracket => "[",
        Tok::RBracket => "]",
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::Dot => ".",
        Tok::Comma => ",",
        Tok::Semicolon => ";",
        Tok::Colon => ":",
        Tok::At => "@",
    };
    tr!("「{symbol}」", "'{symbol}'")
}

fn binary(op: BinOp, lhs: Expr, rhs: Expr) -> Expr {
    Expr::Binary(op, Box::new(lhs), Box::new(rhs))
}

fn field_target(span: Span) -> Error {
    Error::at(pick("フィールドには代入できません（構造体と伝達関数は読むだけです）。伝達関数を変えるときは、tf で作り直してください。", "Cannot assign to a field (structs and transfer functions are read-only). To change a transfer function, create it again with tf."), span)
}

fn bad_target(span: Span) -> Error {
    Error::at(pick("代入の左辺には、変数の名前か、変数の添字を書いてください。", "The left side of an assignment must be a variable name or an indexed variable."), span)
}

fn is_keyword(tok: &Tok, word: &str) -> bool {
    matches!(tok, Tok::Keyword(k) if k == word)
}

impl Parser<'_> {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, k: usize) -> &Tok {
        &self.toks[(self.pos + k).min(self.toks.len() - 1)].tok
    }

    fn span(&self) -> Span {
        self.toks[self.pos].span
    }

    fn prev_end(&self) -> usize {
        self.toks[self.pos.saturating_sub(1)].span.end
    }

    fn advance(&mut self) -> Token {
        let token = self.toks[self.pos].clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek() == tok {
            self.advance();
            true
        } else {
            false
        }
    }

    fn unexpected(&self, expected: &str) -> Error {
        Error::at(tr!("{expected}が必要なところに{}があります。", "Expected {expected} but found {}.", describe(self.peek())), self.span())
    }

    fn ident(&mut self, what: &str) -> Result<String> {
        match self.peek().clone() {
            Tok::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.unexpected(what)),
        }
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Semicolon | Tok::Comma) {
            self.advance();
        }
    }

    fn program(mut self) -> Result<Program> {
        let mut program = Program::default();
        self.skip_separators();
        program.function_file = is_keyword(self.peek(), "function");
        loop {
            self.skip_separators();
            match self.peek() {
                Tok::Eof => return Ok(program),
                tok if is_keyword(tok, "function") => program.functions.push(Arc::new(self.function()?)),
                _ => program.statements.push(self.statement()?),
            }
        }
    }

    // 次が終わりの印（"end" か、terminators にあるキーワード）か
    fn at_terminator(&self, terminators: &[&str]) -> bool {
        match self.peek() {
            Tok::End => terminators.contains(&"end"),
            Tok::Keyword(k) => terminators.contains(&k.as_str()),
            _ => false,
        }
    }

    // 終わりの印か入力の終わりまでの文を読む（終わりの印は読まない）
    fn block(&mut self, terminators: &[&str]) -> Result<Block> {
        let mut block = Vec::new();
        loop {
            self.skip_separators();
            if self.at_terminator(terminators) || *self.peek() == Tok::Eof {
                return Ok(block);
            }
            if is_keyword(self.peek(), "function") {
                return Err(Error::at(pick("関数の定義は、制御構文の中には書けません。", "A function cannot be defined inside a control statement."), self.span()));
            }
            block.push(self.statement()?);
        }
    }

    fn expect_end(&mut self, opener: &str, open: Span) -> Result<()> {
        if self.eat(&Tok::End) {
            return Ok(());
        }
        if *self.peek() == Tok::Eof {
            return Err(Error::at(tr!("「{opener}」に対応する「end」がありません。", "'{opener}' has no matching 'end'."), open));
        }
        Err(self.unexpected(pick("「end」", "'end'")))
    }

    fn statement(&mut self) -> Result<Statement> {
        let start = self.span().start;
        let stmt = match self.peek().clone() {
            Tok::Keyword(word) => self.keyword_statement(&word)?,
            Tok::End => return Err(Error::at(pick("対応するブロックのない「end」があります。", "'end' without a matching block."), self.span())),
            _ => self.simple_statement()?,
        };
        let span = Span::new(start, self.prev_end());
        let display = match self.peek() {
            Tok::Semicolon => {
                self.advance();
                false
            }
            Tok::Comma | Tok::Newline => {
                self.advance();
                true
            }
            Tok::Eof | Tok::End | Tok::Keyword(_) => true,
            _ => return Err(self.unexpected(pick("文の区切り（改行、「;」、「,」）", "a statement separator (newline, ';' or ',')"))),
        };
        Ok(Statement { stmt, span, display })
    }

    fn keyword_statement(&mut self, word: &str) -> Result<Stmt> {
        let open = self.span();
        match word {
            "if" => self.if_statement(open),
            "for" => self.for_statement(open),
            "while" => {
                self.advance();
                let cond = self.expr()?;
                self.loop_depth += 1;
                let body = self.block(&["end"]);
                self.loop_depth -= 1;
                let body = body?;
                self.expect_end("while", open)?;
                Ok(Stmt::While { cond, body })
            }
            "switch" => self.switch_statement(open),
            "try" => self.try_statement(open),
            "break" | "continue" => {
                if self.loop_depth == 0 {
                    return Err(Error::at(tr!("「{word}」は for か while の中でだけ使えます。", "'{word}' can only be used inside for or while."), open));
                }
                self.advance();
                Ok(if word == "break" { Stmt::Break } else { Stmt::Continue })
            }
            "return" => {
                self.advance();
                Ok(Stmt::Return)
            }
            "global" | "persistent" | "parfor" | "spmd" | "classdef" => {
                Err(Error::at(tr!("「{word}」はまだ使えません。", "'{word}' is not supported yet."), open))
            }
            "function" => Err(Error::at(pick("関数の定義は、ファイルの最上位に書いてください。", "Define functions at the top level of a file."), open)),
            _ => {
                let opener = match word {
                    "elseif" | "else" => "if",
                    "case" | "otherwise" => "switch",
                    _ => "try",
                };
                Err(Error::at(tr!("対応する「{opener}」のない「{word}」があります。", "'{word}' without a matching '{opener}'."), open))
            }
        }
    }

    fn if_statement(&mut self, open: Span) -> Result<Stmt> {
        self.advance();
        let mut branches = Vec::new();
        let cond = self.expr()?;
        branches.push((cond, self.block(&["elseif", "else", "end"])?));
        let mut otherwise = None;
        loop {
            if is_keyword(self.peek(), "elseif") {
                self.advance();
                let cond = self.expr()?;
                branches.push((cond, self.block(&["elseif", "else", "end"])?));
            } else if is_keyword(self.peek(), "else") {
                self.advance();
                otherwise = Some(self.block(&["end"])?);
                self.expect_end("if", open)?;
                break;
            } else {
                self.expect_end("if", open)?;
                break;
            }
        }
        Ok(Stmt::If { branches, otherwise })
    }

    fn for_statement(&mut self, open: Span) -> Result<Stmt> {
        self.advance();
        // for (k = 1:n) の形
        let paren = *self.peek() == Tok::LParen && matches!(self.peek_at(1), Tok::Ident(_)) && *self.peek_at(2) == Tok::Assign;
        if paren {
            self.advance();
        }
        let var = self.ident(pick("ループの変数の名前", "a loop variable name"))?;
        if !self.eat(&Tok::Assign) {
            return Err(self.unexpected(pick("「=」", "'='")));
        }
        let iter = self.expr()?;
        if paren && !self.eat(&Tok::RParen) {
            return Err(self.unexpected(pick("「)」", "')'")));
        }
        self.loop_depth += 1;
        let body = self.block(&["end"]);
        self.loop_depth -= 1;
        let body = body?;
        self.expect_end("for", open)?;
        Ok(Stmt::For { var, iter, body })
    }

    fn switch_statement(&mut self, open: Span) -> Result<Stmt> {
        self.advance();
        let subject = self.expr()?;
        let mut cases = Vec::new();
        let mut otherwise = None;
        loop {
            self.skip_separators();
            if is_keyword(self.peek(), "case") {
                self.advance();
                let values = if *self.peek() == Tok::LBrace { self.case_list()? } else { vec![self.expr()?] };
                cases.push((values, self.block(&["case", "otherwise", "end"])?));
            } else if is_keyword(self.peek(), "otherwise") {
                self.advance();
                otherwise = Some(self.block(&["case", "otherwise", "end"])?);
            } else if *self.peek() == Tok::Eof || *self.peek() == Tok::End {
                self.expect_end("switch", open)?;
                return Ok(Stmt::Switch { subject, cases, otherwise });
            } else {
                return Err(self.unexpected(pick("「case」か「otherwise」", "'case' or 'otherwise'")));
            }
        }
    }

    // case {2, 3} の候補
    fn case_list(&mut self) -> Result<Vec<Expr>> {
        self.advance();
        let mut values = Vec::new();
        loop {
            match self.peek() {
                Tok::Comma | Tok::Semicolon => {
                    self.advance();
                }
                Tok::RBrace => {
                    self.advance();
                    return Ok(values);
                }
                _ => values.push(self.expr()?),
            }
        }
    }

    fn try_statement(&mut self, open: Span) -> Result<Stmt> {
        self.advance();
        let body = self.block(&["catch", "end"])?;
        let mut var = None;
        let mut catch = Vec::new();
        if is_keyword(self.peek(), "catch") {
            self.advance();
            // catch err の err（同じ行で、後ろに何もないとき）
            if let Tok::Ident(name) = self.peek().clone()
                && matches!(self.peek_at(1), Tok::Newline | Tok::Semicolon | Tok::Comma | Tok::Eof)
            {
                self.advance();
                var = Some(name);
            }
            catch = self.block(&["end"])?;
        }
        self.expect_end("try", open)?;
        Ok(Stmt::Try { body, var, catch })
    }

    fn function(&mut self) -> Result<Function> {
        let open = self.span();
        self.advance();
        let mut outputs = Vec::new();
        if *self.peek() == Tok::LBracket {
            self.advance();
            loop {
                match self.peek().clone() {
                    Tok::Ident(name) => {
                        self.advance();
                        outputs.push(name);
                    }
                    Tok::Comma => {
                        self.advance();
                    }
                    Tok::RBracket => {
                        self.advance();
                        break;
                    }
                    _ => return Err(self.unexpected(pick("出力の名前", "an output name"))),
                }
            }
            if !self.eat(&Tok::Assign) {
                return Err(self.unexpected(pick("「=」", "'='")));
            }
        } else if matches!(self.peek(), Tok::Ident(_)) && *self.peek_at(1) == Tok::Assign {
            outputs.push(self.ident(pick("出力の名前", "an output name"))?);
            self.advance();
        }
        let name = self.ident(pick("関数の名前", "a function name"))?;
        let mut params = Vec::new();
        if self.eat(&Tok::LParen) {
            loop {
                match self.peek().clone() {
                    Tok::Ident(param) => {
                        self.advance();
                        params.push(param);
                    }
                    Tok::Tilde => {
                        self.advance();
                        params.push("~".into());
                    }
                    Tok::Comma => {
                        self.advance();
                    }
                    Tok::RParen => {
                        self.advance();
                        break;
                    }
                    _ => return Err(self.unexpected(pick("引数の名前", "an argument name"))),
                }
            }
        }
        // 本体は end か、次の function か、入力の終わりまで
        let mut body = Vec::new();
        loop {
            self.skip_separators();
            match self.peek() {
                Tok::End => {
                    self.advance();
                    break;
                }
                Tok::Eof => break,
                tok if is_keyword(tok, "function") => break,
                _ => body.push(self.statement()?),
            }
        }
        Ok(Function { name, params, outputs, body, span: open })
    }

    fn simple_statement(&mut self) -> Result<Stmt> {
        if let (Tok::Ident(name), Tok::CommandArgs(args)) = (self.peek().clone(), self.peek_at(1).clone()) {
            self.advance();
            self.advance();
            return Ok(Stmt::Command(name, args));
        }
        let target_span = self.span();
        let expr = self.expr()?;
        if !self.eat(&Tok::Assign) {
            return Ok(Stmt::Expr(expr));
        }
        let value = self.expr()?;
        let stmt = match expr {
            Expr::Ident(name) => Stmt::Assign(LValue::Var(name), value),
            Expr::Apply(base, args) => match *base {
                Expr::Ident(name) => Stmt::Assign(LValue::Index(name, args), value),
                Expr::Field(..) => return Err(field_target(target_span)),
                _ => return Err(bad_target(target_span)),
            },
            Expr::Field(..) => return Err(field_target(target_span)),
            Expr::Matrix(mut rows) if rows.len() == 1 => {
                let names = rows
                    .remove(0)
                    .into_iter()
                    .map(|e| match e {
                        Expr::Ident(name) => Ok(Some(name)),
                        Expr::Tilde => Ok(None),
                        _ => Err(bad_target(target_span)),
                    })
                    .collect::<Result<Vec<_>>>()?;
                Stmt::MultiAssign(names, value)
            }
            _ => return Err(bad_target(target_span)),
        };
        Ok(stmt)
    }

    fn expr(&mut self) -> Result<Expr> {
        self.oror()
    }

    fn oror(&mut self) -> Result<Expr> {
        let mut lhs = self.andand()?;
        while self.eat(&Tok::BarBar) {
            lhs = binary(BinOp::OrOr, lhs, self.andand()?);
        }
        Ok(lhs)
    }

    fn andand(&mut self) -> Result<Expr> {
        let mut lhs = self.or()?;
        while self.eat(&Tok::AmpAmp) {
            lhs = binary(BinOp::AndAnd, lhs, self.or()?);
        }
        Ok(lhs)
    }

    fn or(&mut self) -> Result<Expr> {
        let mut lhs = self.and()?;
        while self.eat(&Tok::Bar) {
            lhs = binary(BinOp::Or, lhs, self.and()?);
        }
        Ok(lhs)
    }

    fn and(&mut self) -> Result<Expr> {
        let mut lhs = self.comparison()?;
        while self.eat(&Tok::Amp) {
            lhs = binary(BinOp::And, lhs, self.comparison()?);
        }
        Ok(lhs)
    }

    fn comparison(&mut self) -> Result<Expr> {
        let mut lhs = self.range()?;
        loop {
            let op = match self.peek() {
                Tok::EqEq => BinOp::Eq,
                Tok::NotEq => BinOp::Ne,
                Tok::Lt => BinOp::Lt,
                Tok::Le => BinOp::Le,
                Tok::Gt => BinOp::Gt,
                Tok::Ge => BinOp::Ge,
                _ => return Ok(lhs),
            };
            self.advance();
            lhs = binary(op, lhs, self.range()?);
        }
    }

    fn range(&mut self) -> Result<Expr> {
        let start = self.additive()?;
        if !self.eat(&Tok::Colon) {
            return Ok(start);
        }
        let second = self.additive()?;
        if self.eat(&Tok::Colon) {
            let stop = self.additive()?;
            return Ok(Expr::Range(Box::new(start), Some(Box::new(second)), Box::new(stop)));
        }
        Ok(Expr::Range(Box::new(start), None, Box::new(second)))
    }

    fn additive(&mut self) -> Result<Expr> {
        let mut lhs = self.multiplicative()?;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => return Ok(lhs),
            };
            self.advance();
            lhs = binary(op, lhs, self.multiplicative()?);
        }
    }

    fn multiplicative(&mut self) -> Result<Expr> {
        let mut lhs = self.unary()?;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Backslash => BinOp::LeftDiv,
                Tok::DotStar => BinOp::ElemMul,
                Tok::DotSlash => BinOp::ElemDiv,
                Tok::DotBackslash => BinOp::ElemLeftDiv,
                _ => return Ok(lhs),
            };
            self.advance();
            lhs = binary(op, lhs, self.unary()?);
        }
    }

    fn unary_op(&self) -> Option<UnOp> {
        match self.peek() {
            Tok::Minus => Some(UnOp::Neg),
            Tok::Plus => Some(UnOp::Plus),
            Tok::Tilde => Some(UnOp::Not),
            _ => None,
        }
    }

    fn unary(&mut self) -> Result<Expr> {
        // 代入の左辺の [~, i] の「~」
        if *self.peek() == Tok::Tilde && matches!(self.peek_at(1), Tok::Comma | Tok::RBracket) {
            self.advance();
            return Ok(Expr::Tilde);
        }
        match self.unary_op() {
            Some(op) => {
                self.advance();
                Ok(Expr::Unary(op, Box::new(self.unary()?)))
            }
            None => self.power(),
        }
    }

    fn power(&mut self) -> Result<Expr> {
        let mut base = self.postfix()?;
        loop {
            let op = match self.peek() {
                Tok::Caret => BinOp::Pow,
                Tok::DotCaret => BinOp::ElemPow,
                _ => return Ok(base),
            };
            self.advance();
            base = binary(op, base, self.power_operand()?);
        }
    }

    // ^ の右辺。単項演算子を付けられる（2^-1）
    fn power_operand(&mut self) -> Result<Expr> {
        match self.unary_op() {
            Some(op) => {
                self.advance();
                Ok(Expr::Unary(op, Box::new(self.power_operand()?)))
            }
            None => self.postfix(),
        }
    }

    fn postfix(&mut self) -> Result<Expr> {
        let mut expr = self.primary()?;
        loop {
            match self.peek() {
                // 変数や関数の名前の後ろと、フィールドの後ろ（S.GainMargin(1)）に添字を付けられる
                Tok::LParen if matches!(expr, Expr::Ident(_) | Expr::Field(..)) => {
                    let args = self.args()?;
                    expr = Expr::Apply(Box::new(expr), args);
                }
                Tok::Quote => {
                    self.advance();
                    expr = Expr::Postfix(PostOp::CTranspose, Box::new(expr));
                }
                Tok::DotQuote => {
                    self.advance();
                    expr = Expr::Postfix(PostOp::Transpose, Box::new(expr));
                }
                Tok::Dot => {
                    self.advance();
                    let field = self.ident(pick("フィールドの名前", "a field name"))?;
                    expr = Expr::Field(Box::new(expr), field);
                }
                _ => return Ok(expr),
            }
        }
    }

    fn args(&mut self) -> Result<Vec<Expr>> {
        self.advance();
        self.index_depth += 1;
        let mut args = Vec::new();
        if !self.eat(&Tok::RParen) {
            loop {
                let arg = if *self.peek() == Tok::Colon && matches!(self.peek_at(1), Tok::Comma | Tok::RParen) {
                    self.advance();
                    Expr::Colon
                } else {
                    self.expr()?
                };
                args.push(arg);
                if self.eat(&Tok::Comma) {
                    continue;
                }
                if !self.eat(&Tok::RParen) {
                    return Err(self.unexpected(pick("「)」か「,」", "')' or ','")));
                }
                break;
            }
        }
        self.index_depth -= 1;
        Ok(args)
    }

    fn primary(&mut self) -> Result<Expr> {
        let token = self.advance();
        let span = token.span;
        match token.tok {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Imag(v) => Ok(Expr::Imag(v)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Ident(name) => Ok(Expr::Ident(name)),
            Tok::End if self.index_depth > 0 => Ok(Expr::End),
            Tok::End => Err(Error::at(pick("「end」は添字の中でだけ使えます。", "'end' can only be used inside an index."), span)),
            Tok::LParen => {
                let expr = self.expr()?;
                if !self.eat(&Tok::RParen) {
                    return Err(self.unexpected(pick("「)」", "')'")));
                }
                Ok(expr)
            }
            Tok::LBracket => self.matrix(),
            Tok::LBrace => Err(Error::at(pick("セル配列（{ }）は使えません。", "Cell arrays ({ }) are not supported."), span)),
            Tok::At => self.function_handle(span),
            tok => Err(Error::at(tr!("式が必要なところに{}があります。", "Expected an expression but found {}.", describe(&tok)), span)),
        }
    }

    // @ は読んだところから。@name か @(x, y) 式
    fn function_handle(&mut self, at: Span) -> Result<Expr> {
        if let Tok::Ident(name) = self.peek().clone() {
            self.advance();
            return Ok(Expr::FuncRef(name));
        }
        if !self.eat(&Tok::LParen) {
            return Err(self.unexpected(pick("関数の名前か「(」", "a function name or '('")));
        }
        let mut params = Vec::new();
        loop {
            match self.peek().clone() {
                Tok::Ident(name) => {
                    self.advance();
                    params.push(name);
                }
                Tok::Tilde => {
                    self.advance();
                    params.push("~".into());
                }
                Tok::Comma => {
                    self.advance();
                }
                Tok::RParen => {
                    self.advance();
                    break;
                }
                _ => return Err(self.unexpected(pick("引数の名前", "an argument name"))),
            }
        }
        // 本体の中の end は、本体の添字の中でだけ使える
        let saved = std::mem::take(&mut self.index_depth);
        let body = self.expr();
        self.index_depth = saved;
        let body = body?;
        let text = self.src[at.start..self.prev_end()].to_string();
        Ok(Expr::AnonFn(Arc::new(AnonFn { params, body, text })))
    }

    // 「[」は読んだところから
    fn matrix(&mut self) -> Result<Expr> {
        let mut rows: Vec<Vec<Expr>> = vec![Vec::new()];
        loop {
            match self.peek() {
                Tok::RBracket => {
                    self.advance();
                    break;
                }
                Tok::Semicolon | Tok::Newline => {
                    self.advance();
                    rows.push(Vec::new());
                }
                Tok::Comma => {
                    self.advance();
                }
                Tok::Eof => return Err(self.unexpected(pick("「]」", "']'"))),
                _ => {
                    let element = self.expr()?;
                    rows.last_mut().expect("行は 1 つ以上ある").push(element);
                    if !matches!(self.peek(), Tok::RBracket | Tok::Semicolon | Tok::Newline | Tok::Comma) {
                        return Err(self.unexpected(pick("「,」か「;」か「]」", "',', ';' or ']'")));
                    }
                }
            }
        }
        rows.retain(|row| !row.is_empty());
        Ok(Expr::Matrix(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statements(src: &str) -> Block {
        parse(src, &|_| true).unwrap().statements
    }

    fn expr(src: &str) -> Expr {
        match statements(src).remove(0).stmt {
            Stmt::Expr(e) => e,
            other => panic!("式ではない: {other:?}"),
        }
    }

    fn num(v: f64) -> Box<Expr> {
        Box::new(Expr::Num(v))
    }

    #[test]
    fn unary_minus_is_lower_than_power() {
        assert_eq!(expr("-2^2"), Expr::Unary(UnOp::Neg, Box::new(binary(BinOp::Pow, Expr::Num(2.0), Expr::Num(2.0)))));
        assert_eq!(expr("2^-1"), binary(BinOp::Pow, Expr::Num(2.0), Expr::Unary(UnOp::Neg, num(1.0))));
    }

    #[test]
    fn power_is_left_associative() {
        let inner = binary(BinOp::Pow, Expr::Num(2.0), Expr::Num(3.0));
        assert_eq!(expr("2^3^2"), binary(BinOp::Pow, inner, Expr::Num(2.0)));
    }

    #[test]
    fn range_is_lower_than_addition() {
        let stop = binary(BinOp::Add, Expr::Num(2.0), Expr::Num(3.0));
        assert_eq!(expr("1:2+3"), Expr::Range(num(1.0), None, Box::new(stop)));
    }

    #[test]
    fn statements_and_display() {
        let display: Vec<bool> = statements("a = 1; b = 2\nc").iter().map(|s| s.display).collect();
        assert_eq!(display, [false, true, true]);
    }

    #[test]
    fn multi_assign() {
        let program = statements("[r, ~] = size(A)");
        assert!(matches!(&program[0].stmt, Stmt::MultiAssign(names, _) if *names == [Some("r".to_string()), None]));
    }

    #[test]
    fn end_only_in_index() {
        assert!(parse("A(end)", &|_| true).is_ok());
        assert!(parse("end + 1", &|_| true).is_err());
    }

    #[test]
    fn blocks() {
        let program = statements("if x > 0\n y = 1;\nelseif x < 0, y = -1;\nelse\n y = 0;\nend");
        assert!(matches!(&program[0].stmt, Stmt::If { branches, otherwise: Some(_) } if branches.len() == 2));
        let program = statements("for k = 1:3, s = s + k; end");
        assert!(matches!(&program[0].stmt, Stmt::For { var, body, .. } if var == "k" && body.len() == 1));
        let program = statements("switch x\n case {1, 2}\n a = 1;\n otherwise\n a = 2;\nend");
        assert!(matches!(&program[0].stmt, Stmt::Switch { cases, otherwise: Some(_), .. } if cases[0].0.len() == 2));
        let program = statements("try\n error('x')\ncatch err\n disp(err.message)\nend");
        assert!(matches!(&program[0].stmt, Stmt::Try { var: Some(v), .. } if v == "err"));
    }

    #[test]
    fn block_errors() {
        assert!(parse("if x\n y = 1", &|_| true).unwrap_err().message.contains("「if」に対応する「end」"));
        assert!(parse("break", &|_| true).unwrap_err().message.contains("for か while"));
        assert!(parse("else", &|_| true).unwrap_err().message.contains("「if」のない"));
    }

    #[test]
    fn functions_with_and_without_end() {
        let program = parse("function y = f(x)\n y = g(x) + 1;\nend\nfunction z = g(x)\n z = 2*x;\nend\n", &|_| false).unwrap();
        assert!(program.function_file);
        assert_eq!(program.functions.len(), 2);
        assert_eq!((program.functions[0].params.clone(), program.functions[0].outputs.clone()), (vec!["x".to_string()], vec!["y".to_string()]));
        let program = parse("function [a, b] = h(~, x)\n a = x;\n b = 2;\nfunction k\n disp(1)\n", &|_| false).unwrap();
        assert_eq!(program.functions[0].outputs, ["a", "b"]);
        assert_eq!(program.functions[0].params, ["~", "x"]);
        assert_eq!(program.functions[1].name, "k");
        // スクリプトの末尾のローカル関数
        let program = parse("x = sq(3)\nfunction y = sq(x)\n y = x^2;\nend", &|_| false).unwrap();
        assert!(!program.function_file);
        assert_eq!((program.statements.len(), program.functions.len()), (1, 1));
    }

    #[test]
    fn anonymous_functions() {
        let Expr::AnonFn(f) = expr("@(x, y) x.^2 + y") else { panic!() };
        assert_eq!(f.params, ["x", "y"]);
        assert_eq!(f.text, "@(x, y) x.^2 + y");
        assert_eq!(expr("@sin"), Expr::FuncRef("sin".into()));
        let Expr::AnonFn(f) = expr("@(v) v(end)") else { panic!() };
        assert!(matches!(f.body, Expr::Apply(..)));
    }
}
