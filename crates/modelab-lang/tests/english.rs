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

use modelab_lang::{Interp, Output};

// 実行して、表示（警告も含む）とエラーの文を返す
fn run(src: &str) -> (String, Option<String>) {
    english();
    let mut interp = Interp::new();
    let outcome = interp.eval(src);
    let text = outcome
        .output
        .iter()
        .map(|o| match o {
            Output::Text(t) | Output::Warning(t) => t.as_str(),
            Output::Clear => "",
        })
        .collect();
    (text, outcome.error.map(|e| e.message.clone()))
}

fn error(src: &str) -> String {
    run(src).1.unwrap_or_else(|| panic!("{src}: エラーにならない"))
}

#[test]
fn errors() {
    assert_eq!(error("x + 1"), "Undefined variable or function 'x'.");
    assert_eq!(error("zeros(1, 2, 3, 4)"), "The size in 'zeros' can have at most 2 dimensions.");
    assert_eq!(error("sin(1, 2)"), "Wrong number of arguments for 'sin' (expected 1, got 2).");
    assert_eq!(error("[1 2] * [3 4]"), "Matrix sizes do not match for the product: 1×2 and 1×2. The number of columns on the left must equal the number of rows on the right. For an elementwise product, use '.*'.");
    assert_eq!(error("a = [1 2 3]; a(5)"), "Index 5 is out of range (3 elements).");
    assert_eq!(error("linspace('a', 1)"), "Expected a number for the start in linspace ('a').");
    assert_eq!(error("tf(1, [1 1]) + tf(1, [1 1], 0.1)"), "Cannot combine continuous-time and discrete-time transfer functions.");
    assert_eq!(error("help nosuchname"), "No help for 'nosuchname'. Type help for a list of functions, or lookfor word to search.");
}

#[test]
fn syntax_errors() {
    assert_eq!(error("x = (1 + 2"), "Unclosed parenthesis or bracket.");
    assert_eq!(error("if 1"), "'if' has no matching 'end'.");
    assert_eq!(error("x = 1 +"), "Expected an expression but found the end of input.");
    assert_eq!(error("x = 1 != 2"), "Use '~=' instead of '!='.");
}

#[test]
fn output_and_warnings() {
    let (text, _) = run("G = tf(1, [1 1])");
    assert!(text.contains("Continuous-time transfer function."), "{text}");
    let (text, _) = run("G = tf(1, [1 1], 0.1)");
    assert!(text.contains("Sample time: 0.1 seconds\nDiscrete-time transfer function."), "{text}");
    let (text, _) = run("x = 1; whos");
    assert!(text.contains("Name") && text.contains("Size") && text.contains("Bytes") && text.contains("Class"), "{text}");
    let (text, _) = run("tic; toc");
    assert!(text.starts_with("Elapsed time is "), "{text}");
    let (text, _) = run("warning('careful')");
    assert_eq!(text, "Warning: careful\n");
    let (text, _) = run("inv([1 2; 2 4]);");
    assert!(text.contains("Warning: Matrix is singular."), "{text}");
}

#[test]
fn figure_labels() {
    english();
    let mut interp = Interp::new();
    let outcome = interp.eval("step(tf(1, [1 1 1])); figure(2); bode(tf(1, [1 1])); figure(3); margin(tf(1, [1 3 2 0]))");
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    let step = &interp.figure(1).unwrap().axes[0];
    assert_eq!((step.title.as_str(), step.xlabel.as_str(), step.ylabel.as_str()), ("Step Response", "Time (seconds)", "Amplitude"));
    let marks: Vec<&str> = step.marks.iter().map(|m| m.label.as_str()).collect();
    assert!(marks.iter().any(|m| m.starts_with("Peak ")) && marks.iter().any(|m| m.starts_with("Rise time ")) && marks.iter().any(|m| m.starts_with("Final value ")), "{marks:?}");
    let bode = interp.figure(2).unwrap();
    assert_eq!((bode.axes[0].ylabel.as_str(), bode.axes[1].ylabel.as_str(), bode.axes[1].xlabel.as_str()), ("Magnitude (dB)", "Phase (deg)", "Frequency (rad/s)"));
    assert_eq!(interp.figure(3).unwrap().axes[0].title, "Gm = 15.6 dB (at 1.41 rad/s), Pm = 53.4° (at 0.446 rad/s)");
}

#[test]
fn diagram_messages() {
    english();
    let text = r#"{"version": 2, "nodes": [{"id": "in", "kind": "input", "position": {"x": 0, "y": 0}, "label": "R(s)"},
        {"id": "g", "kind": "block", "position": {"x": 100, "y": 0}, "symbol": "G", "flipped": false},
        {"id": "out", "kind": "output", "position": {"x": 200, "y": 0}, "label": "Y(s)"}],
        "wires": [{"id": "w1", "from": {"nodeId": "in", "port": "out"}, "to": {"nodeId": "g", "port": "in"}}]}"#;
    let diagram = modelab_lang::diagram::parse(text).unwrap();
    let derivation = modelab_lang::diagram::derive(&diagram, "in", &modelab_lang::diagram::SignalRef::Output { node_id: "out".into() });
    let issues: Vec<String> = derivation.issues.iter().map(|i| format!("{} {} {}", i.subject, i.label.clone().unwrap_or_default(), i.message)).collect();
    assert!(issues.iter().any(|i| i == "Output terminal Y(s) has an unconnected input"), "{issues:?}");
}

#[test]
fn help_in_english() {
    let (text, _) = run("help bode");
    assert!(text.starts_with(" bode - Bode plot\n\n  bode(G)\n"), "{text}");
    assert!(text.contains("See also: margin, nyquist, freqresp"), "{text}");
    let (text, _) = run("help");
    assert!(text.starts_with("Functions (type \"help name\" for help on a function, or \"lookfor word\" to search)\n"), "{text}");
    assert!(text.contains("\nControl: frequency response\n") && text.contains("  zeros "), "{text}");
    let (text, _) = run("lookfor margin");
    assert!(text.contains("margin") && text.contains("allmargin") && text.contains("Gain margin"), "{text}");
    let (text, _) = run("lookfor zzz");
    assert_eq!(text, "No functions found for 'zzz'.\n");
}
