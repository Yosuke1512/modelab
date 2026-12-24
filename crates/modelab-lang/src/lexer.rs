// 字句解析。MATLAB の規則に合わせて、次のように読む。
// - 行列（[ ]）の中の空白は、要素の区切り（「,」）として扱う（[1 -2] は 2 要素、[1 - 2] は 1 要素）
// - 行列の中の改行は、行の区切り（「;」）として扱う
// - 「'」が転置か文字列の始まりかは、直前の字句で決める
// - 文の頭の「名前 空白 語」は、コマンド形式（format long → format('long')）として読む

use std::collections::HashSet;

use crate::error::{Error, Result, Span};
use crate::lang::pick;
use crate::tr;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Num(f64),
    // 虚数（2i、1.5j）
    Imag(f64),
    Ident(String),
    Str(String),
    // コマンド形式の引数（format long の long）
    CommandArgs(Vec<String>),
    End,
    // 制御構文などのキーワード（フェーズ 0 では使えない）
    Keyword(String),
    Plus,
    Minus,
    Star,
    Slash,
    Backslash,
    Caret,
    DotStar,
    DotSlash,
    DotBackslash,
    DotCaret,
    Quote,
    DotQuote,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Amp,
    Bar,
    AmpAmp,
    BarBar,
    Tilde,
    Assign,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    // err.message の「.」
    Dot,
    Comma,
    Semicolon,
    Colon,
    At,
    Newline,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

// ファイルやフォルダを引数にとるコマンド。空白のある名前を、シェルと同じく " でも囲める
const FILE_COMMANDS: &[&str] = &["cd", "ls", "dir", "mv", "open", "edit", "run", "addpath", "rmpath"];

const KEYWORDS: &[&str] = &[
    "if", "elseif", "else", "for", "while", "switch", "case", "otherwise", "function", "return", "break", "continue",
    "try", "catch", "global", "persistent", "parfor", "spmd", "classdef",
];

pub(crate) fn is_keyword(word: &str) -> bool {
    word == "end" || KEYWORDS.contains(&word)
}

fn is_ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn is_blank(c: u8) -> bool {
    matches!(c, b' ' | b'\t')
}

/// is_variable: その名前が変数かどうか（変数の名前はコマンド形式として読まない）
pub fn tokenize(src: &str, is_variable: &dyn Fn(&str) -> bool) -> Result<Vec<Token>> {
    let lexer = Lexer {
        src,
        b: src.as_bytes(),
        pos: 0,
        toks: Vec::new(),
        groups: Vec::new(),
        is_variable,
        assigned: HashSet::new(),
        function_header: false,
    };
    lexer.run()
}

struct Lexer<'a> {
    src: &'a str,
    b: &'a [u8],
    pos: usize,
    toks: Vec<Token>,
    // 開いているかっこの種類と位置
    groups: Vec<(u8, usize)>,
    is_variable: &'a dyn Fn(&str) -> bool,
    // この入力の中で代入した名前と、関数の引数・for の変数の名前（後ろの行でコマンド形式と取り違えないように）
    assigned: HashSet<String>,
    // function の行を読んでいる（引数と出力の名前を assigned に入れる）
    function_header: bool,
}

impl Lexer<'_> {
    fn at(&self, k: usize) -> u8 {
        self.b.get(self.pos + k).copied().unwrap_or(0)
    }

    fn peek(&self) -> u8 {
        self.at(0)
    }

    fn at_end(&self) -> bool {
        self.pos >= self.b.len()
    }

    fn push(&mut self, tok: Tok, start: usize) {
        self.toks.push(Token { tok, span: Span::new(start, self.pos) });
    }

    fn last(&self) -> Option<&Tok> {
        self.toks.last().map(|t| &t.tok)
    }

    // いちばん内側のかっこが [ か { か
    fn in_matrix(&self) -> bool {
        matches!(self.groups.last(), Some((b'[' | b'{', _)))
    }

    fn at_statement_start(&self) -> bool {
        self.groups.is_empty() && matches!(self.last(), None | Some(Tok::Newline | Tok::Semicolon | Tok::Comma))
    }

    fn prev_ends_value(&self) -> bool {
        matches!(
            self.last(),
            Some(
                Tok::Num(_)
                    | Tok::Imag(_)
                    | Tok::Ident(_)
                    | Tok::Str(_)
                    | Tok::RParen
                    | Tok::RBracket
                    | Tok::RBrace
                    | Tok::Quote
                    | Tok::DotQuote
                    | Tok::End
            )
        )
    }

    fn run(mut self) -> Result<Vec<Token>> {
        loop {
            let spaced = self.skip_blank()?;
            if self.at_end() {
                break;
            }
            if spaced && self.in_matrix() && self.needs_separator() {
                self.push(Tok::Comma, self.pos);
            }
            if self.at_statement_start() && self.command()? {
                continue;
            }
            self.token(spaced)?;
        }
        if let Some(&(_, at)) = self.groups.last() {
            return Err(Error::at(pick("かっこが閉じていません。", "Unclosed parenthesis or bracket."), Span::new(at, at + 1)));
        }
        let end = self.b.len();
        self.toks.push(Token { tok: Tok::Eof, span: Span::new(end, end) });
        Ok(self.toks)
    }

    // 空白・コメント・行の継続（...）を読み飛ばす。読み飛ばしたものがあれば true
    fn skip_blank(&mut self) -> Result<bool> {
        let mut spaced = false;
        loop {
            match self.peek() {
                b' ' | b'\t' => self.pos += 1,
                b'%' if self.block_comment_starts() => self.skip_block_comment()?,
                b'%' => self.skip_line(),
                b'.' if self.at(1) == b'.' && self.at(2) == b'.' => {
                    // 行の継続。行末までと、その改行を読み飛ばす
                    self.skip_line();
                    self.skip_newline();
                }
                _ => return Ok(spaced),
            }
            spaced = true;
        }
    }

    fn skip_line(&mut self) {
        while !self.at_end() && !matches!(self.peek(), b'\n' | b'\r') {
            self.pos += 1;
        }
    }

    fn skip_newline(&mut self) {
        if self.peek() == b'\r' {
            self.pos += 1;
        }
        if self.peek() == b'\n' {
            self.pos += 1;
        }
    }

    fn line_bounds(&self, at: usize) -> (usize, usize) {
        let start = self.src[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = self.src[at..].find(['\n', '\r']).map_or(self.b.len(), |i| at + i);
        (start, end)
    }

    // %{ だけの行は、%} だけの行までのブロックコメントの始まり
    fn block_comment_starts(&self) -> bool {
        let (start, end) = self.line_bounds(self.pos);
        self.src[start..end].trim() == "%{"
    }

    fn skip_block_comment(&mut self) -> Result<()> {
        let opened = self.pos;
        let mut depth = 0;
        loop {
            let (start, end) = self.line_bounds(self.pos);
            match self.src[start..end].trim() {
                "%{" => depth += 1,
                "%}" => depth -= 1,
                _ => {}
            }
            self.pos = end;
            if depth == 0 {
                return Ok(());
            }
            if self.at_end() {
                return Err(Error::at(pick("ブロックコメント「%{」が閉じていません。", "Unclosed block comment '%{'."), Span::new(opened, opened + 2)));
            }
            self.skip_newline();
        }
    }

    // 行列の中の空白を、要素の区切りとみなすか
    fn needs_separator(&self) -> bool {
        if !self.prev_ends_value() {
            return false;
        }
        let (c, n) = (self.peek(), self.at(1));
        match c {
            // 単項の符号（[1 -2]）。後ろに空白があれば二項演算子（[1 - 2]）
            b'+' | b'-' => !is_blank(n) && n != b'=',
            // 文字列の始まり
            b'\'' | b'"' => true,
            // 単項の否定（「~=」は演算子）
            b'~' => n != b'=',
            b'@' | b'(' | b'[' | b'{' => true,
            b'.' => n.is_ascii_digit(),
            _ => is_ident_char(c),
        }
    }

    fn ident_end(&self, start: usize) -> Option<usize> {
        if !self.b.get(start)?.is_ascii_alphabetic() {
            return None;
        }
        let mut end = start + 1;
        while self.b.get(end).is_some_and(|&c| is_ident_char(c)) {
            end += 1;
        }
        Some(end)
    }

    // 文の頭の「名前 空白 語」を、コマンド形式として読む。読んだら true
    fn command(&mut self) -> Result<bool> {
        let start = self.pos;
        let Some(word_end) = self.ident_end(start) else { return Ok(false) };
        let word = &self.src[start..word_end];
        if is_keyword(word) || (self.is_variable)(word) || self.assigned.contains(word) {
            return Ok(false);
        }
        let mut p = word_end;
        while self.b.get(p).is_some_and(|&c| is_blank(c)) {
            p += 1;
        }
        if p == word_end || p >= self.b.len() {
            return Ok(false);
        }
        let c = self.b[p];
        let n = self.b.get(p + 1).copied().unwrap_or(b'\n');
        if matches!(c, b'\n' | b'\r' | b';' | b',' | b'%' | b'(') || (c == b'=' && n != b'=') {
            return Ok(false);
        }
        // 二項演算子の後ろに空白があれば式（a + b、a == b）。ただし、演算子の後ろが文の終わりまで空白だけなら、
        // 式としては必ず誤りなので、コマンドの引数として読む（cd - は cd('-')）
        // mv * フォルダ の * はファイル名のパターンなので、mv だけは式と読まない
        let op = if word == "mv" { 0 } else { operator_len(&self.b[p..]) };
        if op > 0 && self.b.get(p + op).is_none_or(|&c| matches!(c, b' ' | b'\t' | b'\n' | b'\r')) {
            let mut q = p + op;
            while self.b.get(q).is_some_and(|&c| is_blank(c)) {
                q += 1;
            }
            if !self.b.get(q).is_none_or(|&c| matches!(c, b'\n' | b'\r' | b';' | b',' | b'%')) {
                return Ok(false);
            }
        }
        let word = word.to_string();
        self.pos = word_end;
        self.push(Tok::Ident(word.clone()), start);
        self.pos = p;
        let args = self.command_args(FILE_COMMANDS.contains(&word.as_str()))?;
        self.push(Tok::CommandArgs(args), p);
        Ok(true)
    }

    // double_quotes: " でも囲めるか
    fn command_args(&mut self, double_quotes: bool) -> Result<Vec<String>> {
        let mut args = Vec::new();
        let mut current: Option<String> = None;
        while !self.at_end() {
            match self.peek() {
                b'\n' | b'\r' | b';' | b',' | b'%' => break,
                b' ' | b'\t' => {
                    args.extend(current.take());
                    self.pos += 1;
                }
                quote if quote == b'\'' || (quote == b'"' && double_quotes) => {
                    let text = self.quoted(quote)?;
                    current.get_or_insert_default().push_str(&text);
                }
                _ => {
                    let ch = self.src[self.pos..].chars().next().unwrap_or(' ');
                    current.get_or_insert_default().push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        args.extend(current);
        Ok(args)
    }

    // 引用符で囲んだ文字列を読む。引用符を 2 つ重ねると、その引用符 1 文字になる
    fn quoted(&mut self, quote: u8) -> Result<String> {
        let start = self.pos;
        self.pos += 1;
        let mut text = String::new();
        loop {
            if self.at_end() || matches!(self.peek(), b'\n' | b'\r') {
                return Err(Error::at(pick("文字列が閉じていません。", "Unterminated string."), Span::new(start, self.pos)));
            }
            if self.peek() == quote {
                if self.at(1) == quote {
                    text.push(quote as char);
                    self.pos += 2;
                    continue;
                }
                self.pos += 1;
                return Ok(text);
            }
            let ch = self.src[self.pos..].chars().next().unwrap_or(' ');
            text.push(ch);
            self.pos += ch.len_utf8();
        }
    }

    fn token(&mut self, spaced: bool) -> Result<()> {
        let start = self.pos;
        let (c, n) = (self.peek(), self.at(1));
        if matches!(c, b'\n' | b'\r') {
            self.skip_newline();
            if self.in_matrix() {
                self.push(Tok::Semicolon, start);
            } else if self.groups.is_empty() {
                self.function_header = false;
                self.push(Tok::Newline, start);
            }
            return Ok(());
        }
        if c.is_ascii_digit() || (c == b'.' && n.is_ascii_digit()) {
            return self.number();
        }
        if let Some(end) = self.ident_end(start) {
            let word = self.src[start..end].to_string();
            let tok = if word == "end" {
                Tok::End
            } else if KEYWORDS.contains(&word.as_str()) {
                if word == "function" {
                    self.function_header = true;
                }
                Tok::Keyword(word)
            } else {
                let after_keyword = matches!(self.last(), Some(Tok::Keyword(k)) if k == "for" || k == "catch");
                if self.function_header || after_keyword || (self.at_statement_start() && self.followed_by_assign(end)) {
                    self.assigned.insert(word.clone());
                }
                Tok::Ident(word)
            };
            self.pos = end;
            self.push(tok, start);
            return Ok(());
        }
        if c == b'\'' {
            if self.prev_ends_value() && !(spaced && self.in_matrix()) {
                self.pos += 1;
                self.push(Tok::Quote, start);
            } else {
                let text = self.quoted(b'\'')?;
                self.push(Tok::Str(text), start);
            }
            return Ok(());
        }
        if c == b'"' {
            let text = self.quoted(b'"')?;
            self.push(Tok::Str(text), start);
            return Ok(());
        }
        let (tok, len) = match (c, n) {
            (b'.', b'*') => (Tok::DotStar, 2),
            (b'.', b'/') => (Tok::DotSlash, 2),
            (b'.', b'\\') => (Tok::DotBackslash, 2),
            (b'.', b'^') => (Tok::DotCaret, 2),
            (b'.', b'\'') => (Tok::DotQuote, 2),
            (b'.', _) if self.prev_ends_value() && n.is_ascii_alphabetic() => (Tok::Dot, 1),
            (b'.', _) => {
                return Err(Error::at(pick("「.」の使い方が正しくありません。", "Invalid use of '.'."), Span::new(start, start + 1)));
            }
            (b'=', b'=') => (Tok::EqEq, 2),
            (b'~', b'=') => (Tok::NotEq, 2),
            (b'<', b'=') => (Tok::Le, 2),
            (b'>', b'=') => (Tok::Ge, 2),
            (b'&', b'&') => (Tok::AmpAmp, 2),
            (b'|', b'|') => (Tok::BarBar, 2),
            (b'!', _) => {
                let message = if n == b'=' { pick("「!=」ではなく「~=」を使ってください。", "Use '~=' instead of '!='.") } else { pick("否定は「!」ではなく「~」で書いてください。", "Use '~' instead of '!' for negation.") };
                return Err(Error::at(message, Span::new(start, start + 1)));
            }
            (b'+', _) => (Tok::Plus, 1),
            (b'-', _) => (Tok::Minus, 1),
            (b'*', _) => (Tok::Star, 1),
            (b'/', _) => (Tok::Slash, 1),
            (b'\\', _) => (Tok::Backslash, 1),
            (b'^', _) => (Tok::Caret, 1),
            (b'<', _) => (Tok::Lt, 1),
            (b'>', _) => (Tok::Gt, 1),
            (b'&', _) => (Tok::Amp, 1),
            (b'|', _) => (Tok::Bar, 1),
            (b'~', _) => (Tok::Tilde, 1),
            (b'=', _) => (Tok::Assign, 1),
            (b'(', _) => (Tok::LParen, 1),
            (b')', _) => (Tok::RParen, 1),
            (b'[', _) => (Tok::LBracket, 1),
            (b']', _) => (Tok::RBracket, 1),
            (b'{', _) => (Tok::LBrace, 1),
            (b'}', _) => (Tok::RBrace, 1),
            (b',', _) => (Tok::Comma, 1),
            (b';', _) => (Tok::Semicolon, 1),
            (b':', _) => (Tok::Colon, 1),
            (b'@', _) => (Tok::At, 1),
            _ => {
                let ch = self.src[start..].chars().next().unwrap_or(' ');
                let span = Span::new(start, start + ch.len_utf8());
                return Err(Error::at(tr!("使えない文字「{ch}」があります。", "Invalid character '{ch}'."), span));
            }
        };
        match tok {
            Tok::LParen => self.groups.push((b'(', start)),
            Tok::LBracket => self.groups.push((b'[', start)),
            Tok::LBrace => self.groups.push((b'{', start)),
            Tok::RParen => self.close(b'(', start)?,
            Tok::RBracket => self.close(b'[', start)?,
            Tok::RBrace => self.close(b'{', start)?,
            _ => {}
        }
        self.pos += len;
        self.push(tok, start);
        Ok(())
    }

    fn close(&mut self, open: u8, at: usize) -> Result<()> {
        match self.groups.pop() {
            Some((o, _)) if o == open => Ok(()),
            _ => Err(Error::at(pick("かっこの対応が取れていません。", "Mismatched parentheses or brackets."), Span::new(at, at + 1))),
        }
    }

    fn followed_by_assign(&self, mut p: usize) -> bool {
        while self.b.get(p).is_some_and(|&c| is_blank(c)) {
            p += 1;
        }
        self.b.get(p) == Some(&b'=') && self.b.get(p + 1) != Some(&b'=')
    }

    fn number(&mut self) -> Result<()> {
        let start = self.pos;
        while self.peek().is_ascii_digit() {
            self.pos += 1;
        }
        // 1.*2 や 1.' の「.」は演算子の一部。1... は行の継続
        if self.peek() == b'.' && !matches!(self.at(1), b'*' | b'/' | b'\\' | b'^' | b'\'' | b'.') {
            self.pos += 1;
            while self.peek().is_ascii_digit() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), b'e' | b'E') {
            let k = if matches!(self.at(1), b'+' | b'-') { 2 } else { 1 };
            if self.at(k).is_ascii_digit() {
                self.pos += k;
                while self.peek().is_ascii_digit() {
                    self.pos += 1;
                }
            }
        }
        let text = &self.src[start..self.pos];
        let value = text
            .parse::<f64>()
            .map_err(|_| Error::at(tr!("数値「{text}」を読めません。", "Cannot read the number '{text}'."), Span::new(start, self.pos)))?;
        if matches!(self.peek(), b'i' | b'j') && !is_ident_char(self.at(1)) {
            self.pos += 1;
            self.push(Tok::Imag(value), start);
            return Ok(());
        }
        self.push(Tok::Num(value), start);
        Ok(())
    }
}

// 先頭が二項演算子なら、その長さ
fn operator_len(b: &[u8]) -> usize {
    const TWO: &[&[u8]] = &[b"==", b"~=", b"<=", b">=", b"&&", b"||", b".*", b"./", b".\\", b".^"];
    if TWO.iter().any(|op| b.starts_with(op)) {
        return 2;
    }
    match b.first() {
        Some(b'+' | b'-' | b'*' | b'/' | b'\\' | b'^' | b'<' | b'>' | b'&' | b'|' | b':' | b'=') => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(src: &str) -> Vec<Tok> {
        tokenize(src, &|_| false).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn space_separates_elements_in_matrix() {
        use Tok::*;
        assert_eq!(toks("[1 -2]"), [LBracket, Num(1.0), Comma, Minus, Num(2.0), RBracket, Eof]);
        assert_eq!(toks("[1 - 2]"), [LBracket, Num(1.0), Minus, Num(2.0), RBracket, Eof]);
        assert_eq!(toks("[f(1, 2) 3]")[..8], [LBracket, Ident("f".into()), LParen, Num(1.0), Comma, Num(2.0), RParen, Comma]);
    }

    #[test]
    fn quote_is_transpose_or_string() {
        use Tok::*;
        assert_eq!(toks("a'"), [Ident("a".into()), Quote, Eof]);
        assert_eq!(toks("[a 'b']"), [LBracket, Ident("a".into()), Comma, Str("b".into()), RBracket, Eof]);
        assert_eq!(toks("'it''s'"), [Str("it's".into()), Eof]);
    }

    #[test]
    fn dot_operators_after_numbers() {
        use Tok::*;
        assert_eq!(toks("1.*2"), [Num(1.0), DotStar, Num(2.0), Eof]);
        assert_eq!(toks("1.5"), [Num(1.5), Eof]);
        assert_eq!(toks(".5e-1"), [Num(0.05), Eof]);
    }

    #[test]
    fn command_syntax() {
        use Tok::*;
        assert_eq!(toks("format long"), [Ident("format".into()), CommandArgs(vec!["long".into()]), Eof]);
        assert_eq!(toks("disp 'a b'"), [Ident("disp".into()), CommandArgs(vec!["a b".into()]), Eof]);
        assert_eq!(toks("a + b")[1], Plus);
        // 後ろに何もない演算子は、コマンドの引数
        assert_eq!(toks("cd -"), [Ident("cd".into()), CommandArgs(vec!["-".into()]), Eof]);
        assert_eq!(toks("cd - % 戻る")[1], CommandArgs(vec!["-".into()]));
        assert_eq!(toks("cd -;")[1], CommandArgs(vec!["-".into()]));
        assert_eq!(toks("x = 1; x 2")[4], Ident("x".into()));
        assert_eq!(toks("x = 1; x 2")[5], Num(2.0));
    }
}
