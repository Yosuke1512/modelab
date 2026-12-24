// help の説明。組み込み関数と文法のキーワードの説明は help/ja.txt（日本語）と help/en.txt（英語。同じ項目を同じ順に）に書き、
// プログラムに埋め込む。表示の言語の方を使う。自分で書いた関数（.m）は、ファイルの先頭のコメントを説明にする（MATLAB と同じ）。
//
// 説明のファイルの形: 「# 分類」で分類を始める。「## 名前」（別名はカンマで並べる）のあとの 1 行目が要約、残りが本文。
// 「//」で始まる行は書き手のための注で、表示しない。

use std::sync::OnceLock;

use crate::lang::{self, Lang};
use crate::tr;

/// 説明の 1 項目
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub names: Vec<&'static str>,
    pub category: &'static str,
    pub summary: &'static str,
    // 本文（行ごと。末尾の空行は除く）
    pub body: Vec<&'static str>,
}

/// 文法のキーワード（組み込み関数ではないが、説明がある）
pub const KEYWORDS: &[&str] =
    &["if", "elseif", "else", "for", "while", "switch", "case", "otherwise", "try", "catch", "function", "break", "continue", "return", "end"];

fn parse(text: &'static str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut category = "";
    let mut awaiting_summary = false;
    for line in text.lines() {
        if line.starts_with("//") {
            continue;
        }
        if let Some(names) = line.strip_prefix("## ") {
            entries.push(Entry { names: names.split(',').map(str::trim).collect(), category, summary: "", body: Vec::new() });
            awaiting_summary = true;
        } else if let Some(name) = line.strip_prefix("# ") {
            category = name.trim();
            awaiting_summary = false;
        } else if let Some(entry) = entries.last_mut().filter(|e| e.category == category) {
            if awaiting_summary {
                if !line.trim().is_empty() {
                    entry.summary = line.trim();
                    awaiting_summary = false;
                }
            } else {
                entry.body.push(line);
            }
        }
    }
    for entry in &mut entries {
        while entry.body.last().is_some_and(|l| l.trim().is_empty()) {
            entry.body.pop();
        }
    }
    entries
}

/// 本文の「関連:」の行の見出し（[日本語, 英語]）
pub const SEE_ALSO: [&str; 2] = ["関連:", "See also:"];

/// ある言語のすべての説明（書いた順）
pub fn catalog_for(language: Lang) -> &'static [Entry] {
    static JA: OnceLock<Vec<Entry>> = OnceLock::new();
    static EN: OnceLock<Vec<Entry>> = OnceLock::new();
    match language {
        Lang::Ja => JA.get_or_init(|| parse(include_str!("help/ja.txt"))),
        Lang::En => EN.get_or_init(|| parse(include_str!("help/en.txt"))),
    }
}

/// 表示の言語のすべての説明
pub fn catalog() -> &'static [Entry] {
    catalog_for(lang::language())
}

pub fn lookup(name: &str) -> Option<&'static Entry> {
    catalog().iter().find(|e| e.names.contains(&name))
}

/// 1 つの項目の表示（「 名前 - 要約」と本文）
pub fn entry_text(entry: &Entry) -> String {
    let mut s = format!(" {} - {}\n", entry.names.join(", "), entry.summary);
    if !entry.body.is_empty() {
        s.push('\n');
        for line in &entry.body {
            s.push_str(line);
            s.push('\n');
        }
    }
    s
}

// 名前と要約を、名前の右をそろえて並べる
fn listing<'a>(entries: impl Iterator<Item = &'a Entry>) -> String {
    let entries: Vec<&Entry> = entries.collect();
    let width = entries.iter().map(|e| e.names.join(", ").chars().count()).max().unwrap_or(0) + 2;
    entries.iter().map(|e| format!("  {:<width$}{}\n", e.names.join(", "), e.summary)).collect()
}

/// 関数の一覧（分類ごと）
pub fn index_text() -> String {
    let mut s = tr!("関数の一覧（「help 名前」で説明を出します。「lookfor 言葉」で探せます）\n", "Functions (type \"help name\" for help on a function, or \"lookfor word\" to search)\n");
    let mut categories: Vec<&str> = Vec::new();
    for e in catalog() {
        if !categories.contains(&e.category) {
            categories.push(e.category);
        }
    }
    for category in categories {
        s.push_str(&format!("\n{category}\n"));
        s.push_str(&listing(catalog().iter().filter(|e| e.category == category)));
    }
    s
}

/// 名前か要約に、言葉を含む項目（大文字と小文字は区別しない）
pub fn search_text(keyword: &str) -> String {
    let key = keyword.to_lowercase();
    let found: Vec<&Entry> = catalog().iter().filter(|e| e.names.iter().any(|n| n.to_lowercase().contains(&key)) || e.summary.to_lowercase().contains(&key)).collect();
    if found.is_empty() {
        return tr!("「{keyword}」を含む関数は見つかりませんでした。\n", "No functions found for '{keyword}'.\n");
    }
    listing(found.into_iter())
}

/// 自分で書いた関数・スクリプトの説明（function の行のすぐ後のコメント。なければファイルの先頭のコメント）
pub fn file_help(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let comments = |start: usize| -> Vec<String> {
        lines[start.min(lines.len())..]
            .iter()
            .map(|l| l.trim_start())
            .take_while(|l| l.starts_with('%') && !l.starts_with("%{"))
            .map(|l| {
                let body = l.trim_start_matches('%');
                body.strip_prefix(' ').unwrap_or(body).to_string()
            })
            .collect()
    };
    let first = lines.iter().position(|l| !l.trim().is_empty())?;
    let mut block = if lines[first].trim_start().starts_with("function") { comments(first + 1) } else { Vec::new() };
    if block.is_empty() {
        block = comments(first);
    }
    if block.is_empty() {
        return None;
    }
    Some(block.iter().map(|l| format!("  {l}\n")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_comments() {
        let f = "function y = sq(x)\n% SQ  2 乗する\n%   y = sq(x)\ny = x.^2;\n";
        assert_eq!(file_help(f).unwrap(), "  SQ  2 乗する\n    y = sq(x)\n");
        let s = "% 円を描くスクリプト\n%\n% 半径は r\nt = 0:0.1:7;\n";
        assert_eq!(file_help(s).unwrap(), "  円を描くスクリプト\n  \n  半径は r\n");
        // function の前にコメントがある形
        let g = "% G  説明\nfunction g()\nend\n";
        assert_eq!(file_help(g).unwrap(), "  G  説明\n");
        assert_eq!(file_help("x = 1;\n"), None);
    }
}
