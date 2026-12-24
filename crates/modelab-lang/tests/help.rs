// help・doc・lookfor と、説明の一覧（help/ja.txt）のテスト（フェーズ 4 の段階 2）。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use modelab_lang::help::{self, KEYWORDS, SEE_ALSO};
use modelab_lang::lang::Lang;
use modelab_lang::{Interp, Output, builtin_names};

fn output(interp: &mut Interp, src: &str) -> String {
    let outcome = interp.eval(src);
    assert!(outcome.error.is_none(), "{src}: {:?}", outcome.error);
    outcome
        .output
        .iter()
        .map(|o| match o {
            Output::Text(t) | Output::Warning(t) => t.as_str(),
            Output::Clear => "",
        })
        .collect()
}

#[test]
fn every_builtin_has_help() {
    let missing: Vec<&str> = builtin_names().into_iter().filter(|n| help::lookup(n).is_none()).collect();
    assert!(missing.is_empty(), "説明のない組み込み関数: {missing:?}");
    // 説明の名前は、組み込み関数か文法のキーワード（古い説明を残さない）
    let names = builtin_names();
    let stale: Vec<&str> = help::catalog().iter().flat_map(|e| e.names.iter().copied()).filter(|n| !names.contains(n) && !KEYWORDS.contains(n)).collect();
    assert!(stale.is_empty(), "組み込み関数でもキーワードでもない説明: {stale:?}");
    // 同じ名前の説明は 1 つ。要約は空でない
    let mut all: Vec<&str> = help::catalog().iter().flat_map(|e| e.names.iter().copied()).collect();
    all.sort_unstable();
    let before = all.len();
    all.dedup();
    assert_eq!(all.len(), before, "同じ名前の説明が 2 つある");
    assert!(help::catalog().iter().all(|e| !e.summary.is_empty() && !e.category.is_empty()));
}

#[test]
fn related_names_exist() {
    // 「関連:」（See also:）に書いた名前は、説明があるもの
    let mut broken = Vec::new();
    for (language, heading) in [(Lang::Ja, SEE_ALSO[0]), (Lang::En, SEE_ALSO[1])] {
        let catalog = help::catalog_for(language);
        for entry in catalog {
            for line in &entry.body {
                if let Some(list) = line.trim().strip_prefix(heading) {
                    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                        if !catalog.iter().any(|e| e.names.contains(&name)) {
                            broken.push(format!("{language:?} {} → {name}", entry.names[0]));
                        }
                    }
                }
            }
        }
    }
    assert!(broken.is_empty(), "説明のない関連: {broken:?}");
}

#[test]
fn english_matches_japanese() {
    // 英語の説明は、日本語と同じ項目を同じ順に、同じ分類の区切りで持つ。英語の文に日本語が混じらない
    let (ja, en) = (help::catalog_for(Lang::Ja), help::catalog_for(Lang::En));
    let names = |c: &[help::Entry]| c.iter().map(|e| e.names.clone()).collect::<Vec<_>>();
    assert_eq!(names(ja), names(en));
    let mut differ = Vec::new();
    for (j, e) in ja.iter().zip(en) {
        if ja.iter().position(|x| x.category == j.category) != en.iter().position(|x| x.category == e.category) {
            differ.push(format!("{}: 分類の区切りが違う", j.names[0]));
        }
        if j.body.len() != e.body.len() {
            differ.push(format!("{}: 本文の行の数が違う（{} と {}）", j.names[0], j.body.len(), e.body.len()));
        }
        let japanese = |s: &str| s.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c));
        if japanese(e.summary) || e.body.iter().any(|l| japanese(l)) || japanese(e.category) {
            differ.push(format!("{}: 英語の説明に日本語がある", e.names[0]));
        }
        if e.body.last().is_some_and(|l| !l.starts_with(SEE_ALSO[1])) != j.body.last().is_some_and(|l| !l.starts_with(SEE_ALSO[0])) {
            differ.push(format!("{}: 関連の行が合わない", j.names[0]));
        }
    }
    assert!(differ.is_empty(), "{differ:#?}");
}

#[test]
fn help_output() {
    let mut interp = Interp::new();
    let text = output(&mut interp, "help bode");
    assert!(text.starts_with(" bode - ボード線図\n\n  bode(G)\n"), "{text}");
    assert!(text.contains("関連: margin, nyquist, freqresp"));
    assert_eq!(output(&mut interp, "doc bode"), text);
    assert!(output(&mut interp, "help('for')").starts_with(" for - 決まった回数だけくり返す"));
    assert!(output(&mut interp, "help Inf").starts_with(" Inf, inf - 無限大"));
    let index = output(&mut interp, "help");
    assert!(index.contains("\n制御系: 周波数応答\n") && index.contains("  bode ") && index.contains("  zeros "), "{index}");
    let found = output(&mut interp, "lookfor 余裕");
    assert!(found.contains("margin") && found.contains("allmargin") && !found.contains("bode"), "{found}");
    assert!(output(&mut interp, "lookfor zzz").contains("見つかりませんでした"));
    let error = interp.eval("help nosuchname").error.unwrap();
    assert!(error.message.contains("「nosuchname」の説明はありません"));
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

#[test]
fn help_for_user_files() {
    let dir = std::env::temp_dir().join(format!("modelab-help-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("sq.m"), "function y = sq(x)\n% SQ  2 乗する\n%   y = sq(x)\ny = x.^2;\nend\n").unwrap();
    std::fs::write(dir.join("nocomment.m"), "x = 1;\n").unwrap();
    // 組み込み関数と同じ名前のファイルは、ファイルを優先する（名前の探し方と同じ）
    std::fs::write(dir.join("magic.m"), "% 自分の magic\nx = 1;\n").unwrap();
    let mut interp = Interp::new();
    interp.set_cwd(PathBuf::from(&dir)).unwrap();
    assert_eq!(output(&mut interp, "help sq"), "  SQ  2 乗する\n    y = sq(x)\n");
    assert_eq!(output(&mut interp, "help sq.m"), "  SQ  2 乗する\n    y = sq(x)\n");
    assert!(output(&mut interp, "help nocomment").contains("説明のコメントがありません"));
    assert_eq!(output(&mut interp, "help magic"), "  自分の magic\n");
}

#[test]
fn documented_forms_run() {
    // 説明に書いた使い方のうち、ほかのテストで確かめていないもの
    let forms = [
        "xlim([0 1]); xlim auto; ylim auto", "legend('a'); legend show; legend off", "axis auto; axis tight; axis equal; axis normal", "grid on; grid off", "close all; figure(3); h = figure; close(3); close all",
        "subplot(211)", "Inf(2, 3); NaN(2); true(2, 3); false(2); eps(1)", "all(magic(3) > 0, 2)", "std(magic(3), 1); var(magic(3), 1, 2)", "[n, d] = tfdata(tf(1, [1 1]), 'v')",
        "bandwidth(tf(1, [1 1]), -6)", "c2d(tf(1, [1 1]), 0.1, 'foh'); c2d(tf(1, [1 1]), 0.1, 'matched'); d2c(c2d(tf(1, [1 1]), 0.1), 'tustin')", "x = 1:3; clear x y", "format long; format short; format compact; format loose; format",
        "s = tf('s'); G = 1/(s^2 + 2*s + 1); z = tf('z', 0.1)", "q = integral(@(t) t.^2, 0, 1, 'RelTol', 1e-8, 'AbsTol', 1e-12)", "repmat([1 2], 2); repmat([1 2], [2 1])", "colon(1, 2, 7)", "minreal(tf([1 1], [1 3 2]), 1e-6)",
        "S = stepinfo(tf(1, [1 1 1]), 'SettlingTimeThreshold', 0.05, 'RiseTimeLimits', [0.05 0.95])", "a = ['1 行目', newline, '2 行目']", "f = str2func('sin'); feval(f, 0); feval('sin', 0)",
    ];
    for form in forms {
        let mut interp = Interp::new();
        let outcome = interp.eval(&format!("{form};"));
        assert!(outcome.error.is_none(), "{form}: {:?}", outcome.error);
    }
}
