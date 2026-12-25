// examples/ のサンプルのスクリプトと関数が動くか（手で試してもらう内容と同じ）。

use std::path::PathBuf;

use modelab_lang::{Interp, Output};

fn examples(dir: &str) -> Interp {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(dir);
    let mut interp = Interp::new();
    interp.set_cwd(path).unwrap();
    interp
}

fn run(interp: &mut Interp, src: &str) -> String {
    let outcome = interp.eval(src);
    assert!(outcome.error.is_none(), "{src}: {:?}", outcome.error);
    outcome.output.iter().map(|o| match o {
        Output::Text(t) | Output::Warning(t) => t.as_str(),
            Output::Clear => "",
    }).collect()
}

#[test]
fn phase1_examples() {
    let mut interp = examples("phase1");
    assert_eq!(run(&mut interp, "fib"), "f( 1) = 1\nf( 2) = 1\nf( 3) = 2\nf( 4) = 3\nf( 5) = 5\n...\nf(15) = 610\n");
    assert_eq!(interp.figure(1).unwrap().current_axes().title, "Fibonacci");
    assert_eq!(run(&mut interp, "[m, s] = stats([2 4 4 4 5 5 7 9])"), "m =\n\n     5\n\ns =\n\n    2.1381\n\n");
    assert_eq!(run(&mut interp, "fact(10)"), "ans =\n\n     3628800\n\n");
    assert_eq!(run(&mut interp, "grade"), " 95 点: A\n 72 点: C\n 58 点: D\n 81 点: B\n 40 点: D\n");
    let error = interp.eval("use_check").error.unwrap();
    assert_eq!(error.message, "正の値が必要です（最小値は -2）");
    assert_eq!(error.identifier, "check:negative");
    assert_eq!(error.location.as_ref().unwrap().line, 4);
    assert_eq!(error.stack.iter().map(|l| l.line).collect::<Vec<_>>(), [3, 1]);
}

#[test]
fn phase1_numerics_example() {
    let mut interp = examples("phase1");
    assert_eq!(
        run(&mut interp, "numerics"),
        "|z| = 5、偏角 = 0.9273 rad\nA の固有値: -2, -1\n特性多項式の係数: [1 3 2]\ns^2 + 2s + 5 = 0 の根: -1 ± 2i\nt^3 - 2t - 5 = 0 の根: 2.094551\nexp(-t^2) の 0〜Inf の積分: 0.886227（√π/2 = 0.886227）\n"
    );
}

#[test]
fn phase1_io_example() {
    // 書き出すファイルでサンプルのフォルダを汚さないよう、写したフォルダで実行する
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/phase1");
    let dir = std::env::temp_dir().join(format!("modelab-io-example-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["io_demo.m", "measurements.csv"] {
        std::fs::copy(source.join(name), dir.join(name)).unwrap();
    }
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    assert_eq!(
        run(&mut interp, "io_demo"),
        "抵抗の平均: 10.39 Ω\nMAT から読み戻した R の数: 4、CSV と同じ: 1\nreport.txt の 1 行目:  0.5 s:  10.91 Ω\n"
    );
}

#[test]
fn phase1_plots_example() {
    let mut interp = examples("phase1");
    run(&mut interp, "plots");
    let figure = interp.figure(1).unwrap();
    assert_eq!((figure.rows, figure.cols, figure.axes.len()), (2, 2, 4));
    let titles: Vec<&str> = figure.axes.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["三角関数", "一次遅れのゲイン", "離散時間の応答", "累積（階段）"]);
    assert_eq!(interp.figure(2).unwrap().current_axes().title, "k = 30");
}

#[test]
fn phase2_tf_example() {
    let mut interp = examples("phase2");
    let output = run(&mut interp, "tf_basics");
    assert!(output.contains("T =\n\n        2\n  -------------\n  s^2 + 2 s + 3\n"), "{output}");
    assert!(output.contains("Gd =\n\n    0.5\n  -------\n  z - 0.5\n\nサンプル時間: 0.1 秒"), "{output}");
    assert!(output.contains("減衰比"), "{output}");
    let t = interp.variables().into_iter().find(|v| v.name == "T").unwrap();
    assert_eq!((t.class.as_str(), t.value.as_str()), ("tf", "2/(s^2+2s+3)"));
    let _ = std::fs::remove_file(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/phase2/systems.mat"));
}

#[test]
fn phase2_frequency_example() {
    let mut interp = examples("phase2");
    let output = run(&mut interp, "frequency");
    assert!(output.contains("Gm =\n\n     6.0000\n") || output.contains("Gm =\n\n    6.0000\n"), "{output}");
    assert!(output.contains("GainMargin: 6.0000"), "{output}");
    assert_eq!(interp.figure(2).unwrap().axes[0].title, "Gm = 15.6 dB（1.41 rad/s）、Pm = 53.4°（0.446 rad/s）");
    assert_eq!(interp.figure(3).unwrap().axes[0].title, "ナイキスト線図");
    assert_eq!(interp.figure(4).unwrap().axes.len(), 2);
}

#[test]
fn phase2_time_example() {
    let mut interp = examples("phase2");
    let output = run(&mut interp, "time");
    assert!(output.contains("    Overshoot: 10.8453"), "{output}");
    assert_eq!(interp.figure(1).unwrap().axes[0].title, "ステップ応答");
    assert_eq!(interp.figure(2).unwrap().axes[0].title, "ボード線図");
    assert_eq!(interp.figure(3).unwrap().axes[0].series[1].kind, modelab_lang::SeriesKind::Stairs);
    assert_eq!(interp.figure(4).unwrap().axes.len(), 2);
    assert_eq!(interp.figure(6).unwrap().axes[0].title, "極と零点");
}

#[test]
fn phase2_discrete_example() {
    let mut interp = examples("phase2");
    let output = run(&mut interp, "discrete");
    assert!(output.contains("サンプル時間: 0.5 秒"), "{output}");
    assert!(output.contains("H =\n\n         1\n  ---------------\n  s^2 + 0.4 s + 4\n"), "{output}");
    assert_eq!(interp.figure(1).unwrap().axes[0].series.len(), 3);
    assert_eq!(interp.figure(2).unwrap().axes[0].series.len(), 3);
}

// samples/ の授業のサンプル（フェーズ 4 の段階 5）。すべてのスクリプトがエラーなく動き、説明に書いた値になるか
#[test]
fn lesson_samples() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    let lessons: Vec<String> = {
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.starts_with("lesson") && n.ends_with(".m")).collect();
        names.sort();
        names
    };
    assert_eq!(lessons.len(), 10);
    let mut outputs = std::collections::HashMap::new();
    for name in &lessons {
        let mut interp = Interp::new();
        interp.set_cwd(dir.clone()).unwrap();
        outputs.insert(name.trim_end_matches(".m").to_string(), run(&mut interp, name.trim_end_matches(".m")));
    }
    let has = |lesson: &str, text: &str| assert!(outputs[lesson].contains(text), "{lesson} に「{text}」がない:\n{}", outputs[lesson]);
    has("lesson01_basics", "1 から 10 までの和は 55");
    has("lesson02_transfer_functions", "Lm =\n\n    1\n  -----\n  s + 2");
    has("lesson03_step_response", "t = T: 1.264（最終値の 63.2%）");
    has("lesson03_step_response", "Overshoot: 16.3034");
    has("lesson04_frequency_response", "ゲイン余裕 15.56 dB（1.414 rad/s）、位相余裕 53.4°（0.446 rad/s）");
    has("lesson04_frequency_response", "K = 8: ゲイン余裕  -2.50 dB、位相余裕   -7.5°、閉ループは不安定");
    has("lesson05_stability", "K =  6.1: 極の実部の最大  0.0045");
    has("lesson06_steady_state_error", "e_ramp =\n\n     1\n");
    has("lesson06_steady_state_error", "t = 40 s での偏差 r - y = 1.0001");
    has("lesson07_block_diagrams", "'G/(1 + G*H)'");
    has("lesson07_block_diagrams", "T_servo =\n\n        16\n  --------------\n  s^2 + 2 s + 16");
    has("lesson08_pid", "定常値: P 0.500、PI 1.000、PID 1.000");
    has("lesson08_pid", "外乱の定常の影響: P 0.500、PID 0.000");
    has("lesson09_discrete", "Ts = 2.0 s: 閉ループは不安定");
    has("lesson10_simulation", "20 秒後の水位: 1.001 と 0.500");
}

// docs/tutorial.md のコードを上から順に実行する（手順どおりに打って、エラーが出ないか）
#[test]
fn tutorial_code() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tutorial = std::fs::read_to_string(root.join("docs/tutorial.md")).unwrap().replace("\r\n", "\n");
    let blocks: Vec<&str> = tutorial.split("```matlab\n").skip(1).map(|rest| rest.split("```").next().unwrap()).collect();
    assert_eq!(blocks.len(), 9);
    let mut interp = Interp::new();
    interp.set_cwd(root.join("samples")).unwrap();
    let mut outputs = Vec::new();
    for block in blocks {
        if block.contains("% エラー:") {
            let error = interp.eval(block).error.expect(block);
            assert!(error.to_string().contains("要素の添字が範囲外です: 5（要素の数は 3）。"), "{error}");
            outputs.push(String::new());
            continue;
        }
        if block.contains("diagtf('pid_control.mld'") {
            // 前の章で実行しておくサンプル
            run(&mut interp, "lesson08_pid");
        }
        // 画像の保存は、アプリの画面がないとできない（tests/graphics.rs で確かめる）
        let code: String = block.lines().filter(|l| !l.starts_with("saveas") && !l.starts_with("exportgraphics")).map(|l| format!("{l}\n")).collect();
        outputs.push(run(&mut interp, &code));
    }
    assert!(outputs[6].contains("0.5000") && outputs[6].contains("     0\n"), "{}", outputs[6]);
}
