// help・doc・lookfor と、説明の一覧（help/ja.txt）のテスト（フェーズ 4 の段階 2）。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use modelab_lang::help::{self, KEYWORDS};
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
    // 「関連:」に書いた名前は、説明があるもの
    let mut broken = Vec::new();
    for entry in help::catalog() {
        for line in &entry.body {
            if let Some(list) = line.trim().strip_prefix("関連:") {
                for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                    if help::lookup(name).is_none() {
                        broken.push(format!("{} → {name}", entry.names[0]));
                    }
                }
            }
        }
    }
    assert!(broken.is_empty(), "説明のない関連: {broken:?}");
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
