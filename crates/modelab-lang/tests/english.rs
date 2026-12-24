// 英語の表示のテスト（フェーズ 4 の段階 3）。言語はアプリ全体で 1 つなので、英語のテストはこのファイルにまとめる
// （テストのファイルごとに別のプロセスで動くので、ほかのテストの日本語の文に影響しない）。

use modelab_lang::lang::{Lang, set_language};
use modelab_lang::tr;

fn english() {
    set_language(Lang::En);
}

#[test]
fn tr_macro() {
    english();
    let name = "x";
    let n = 3;
    assert_eq!(tr!("「{name}」が {n} 個", "{n} of '{name}'"), "3 of 'x'");
    assert_eq!(tr!("{} と {}", "{1} and {0}", 1, 2), "2 and 1");
}
