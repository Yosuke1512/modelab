// 表示の言語（エラー・警告・表示・help）。アプリ全体で 1 つで、画面の設定で切り替える。既定は日本語。
// 文は tr!("日本語の文 {x}", "English text {x}") のように 2 つを並べて書き、今の言語の方を使う。

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ja,
    En,
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn language() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == Lang::En as u8 { Lang::En } else { Lang::Ja }
}

pub fn english() -> bool {
    language() == Lang::En
}

/// 今の言語の方の文（書式のない短い文）
pub fn pick(ja: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { ja }
}

/// 今の言語の方の文を format! する。書式の変数は 2 つの文で同じものを使う（言語の切り替えのテストは tests/english.rs）
#[macro_export]
macro_rules! tr {
    ($ja:literal, $en:literal $(,)?) => {
        if $crate::lang::english() { format!($en) } else { format!($ja) }
    };
    ($ja:literal, $en:literal, $($arg:tt)+) => {
        if $crate::lang::english() { format!($en, $($arg)+) } else { format!($ja, $($arg)+) }
    };
}
