// 制御構文・関数・スクリプト・無名関数・エラー・中断のテスト（フェーズ 1 の段階 1）。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use modelab_lang::{Interp, Output};

fn text(output: &[Output]) -> String {
    output
        .iter()
        .map(|o| match o {
            Output::Text(t) | Output::Warning(t) => t.as_str(),
            Output::Clear => "",
        })
        .collect()
}

fn run_in(interp: &mut Interp, src: &str) -> String {
    let outcome = interp.eval(src);
    assert!(outcome.error.is_none(), "{src}: {:?}", outcome.error);
    text(&outcome.output)
}

fn run(src: &str) -> String {
    run_in(&mut Interp::new(), src)
}

fn error(src: &str) -> String {
    Interp::new().eval(src).error.unwrap_or_else(|| panic!("{src} はエラーにならない")).message.clone()
}

/// テストごとの空のフォルダ
fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("modelab-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn interp_in(dir: &PathBuf, files: &[(&str, &str)]) -> Interp {
    for (name, content) in files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let mut interp = Interp::new();
    interp.set_cwd(dir).unwrap();
    interp
}

#[test]
fn if_elseif_else() {
    let src = "for x = [-2 0 3]\n if x > 0\n  disp('正')\n elseif x < 0\n  disp('負')\n else\n  disp('零')\n end\nend";
    assert_eq!(run(src), "負\n零\n正\n");
    assert_eq!(run("if [], disp('a'), else, disp('b'), end"), "b\n");
    assert_eq!(run("if [1 1 0], disp('a'), else, disp('b'), end"), "b\n");
}

#[test]
fn loops() {
    assert_eq!(run("s = 0; for k = 1:100, s = s + k; end; s"), "s =\n\n        5050\n\n");
    // 行列は列ごとに回る
    assert_eq!(run("for v = [1 2; 3 4], disp(v'), end"), "     1     3\n     2     4\n");
    assert_eq!(run("n = 0; while true, n = n + 1; if n >= 3, break; end, end; n"), "n =\n\n     3\n\n");
    assert_eq!(run("s = 0; for k = 1:5, if mod(k, 2) == 0, continue; end, s = s + k; end; s"), "s =\n\n     9\n\n");
    // 1:0 では 1 回も回らない
    assert_eq!(run("c = 0; for k = 1:0, c = c + 1; end; c"), "c =\n\n     0\n\n");
    // ループの変数は最後の値が残る
    assert_eq!(run("for k = 0:0.5:1, end; k"), "k =\n\n     1\n\n");
}

#[test]
fn switch_case() {
    let src = "function r = name(x)\n switch x\n  case 1\n   r = 'one';\n  case {2, 3}\n   r = 'few';\n  otherwise\n   r = 'many';\n end\nend";
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("name.m", src)]);
    assert_eq!(run_in(&mut interp, "disp(name(1)), disp(name(3)), disp(name(9))"), "one\nfew\nmany\n");
    assert_eq!(run("s = 'b'; switch s, case 'a', disp(1), case {'b', 'c'}, disp(2), end"), "     2\n");
}

#[test]
fn try_catch_and_errors() {
    assert_eq!(run("try\n error('壊れた: %d', 5)\ncatch err\n disp(err.message)\nend"), "壊れた: 5\n");
    assert_eq!(run("try, error('my:id', 'x'), catch e, disp(e.identifier), end"), "my:id\n");
    assert_eq!(run("try, undefined_thing, catch, disp('受けた'), end"), "受けた\n");
    assert!(error("try, error('内側'), catch e, rethrow(e), end").contains("内側"));
    assert_eq!(error("error('a:b')"), "a:b");
    assert_eq!(run("warning('気をつけて: %d', 3)"), "警告: 気をつけて: 3\n");
    assert_eq!(run("try, error('x'), catch, end; disp(lasterr)"), "x\n");
}

#[test]
fn script_with_local_functions() {
    let src = "y = sq(3) + twice(2)\nfunction r = sq(x)\n r = x^2;\nend\nfunction r = twice(x)\n r = 2*x;\nend\n";
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("demo.m", src)]);
    // スクリプトの変数は、呼んだワークスペースに残る
    assert_eq!(run_in(&mut interp, "demo"), "y =\n\n    13\n\n");
    assert!(interp.variable("y").is_some());
    // run でパスを指定して実行する
    assert_eq!(run_in(&mut interp, "clear; run('demo.m'); disp(y)"), "y =\n\n    13\n\n    13\n");
}

#[test]
fn function_files() {
    let stats = "function [m, s] = stats(v)\n% 平均と標準偏差\nm = mean(v);\nif nargout > 1\n  s = std(v);\nend\nend\n";
    let fact = "function r = fact(n)\nif n <= 1\n  r = 1;\nelse\n  r = n * fact(n - 1);\nend\n";
    let opt = "function r = opt(a, b)\nif nargin < 2\n  b = 10;\nend\nr = a + b;\n";
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("stats.m", stats), ("fact.m", fact), ("opt.m", opt)]);
    assert_eq!(run_in(&mut interp, "[m, s] = stats([2 4 4 4 5 5 7 9]);, disp([m s])"), "    5.0000    2.1381\n");
    assert_eq!(run_in(&mut interp, "fact(5)"), "ans =\n\n   120\n\n");
    assert_eq!(run_in(&mut interp, "disp([opt(1) opt(1, 2)])"), "    11     3\n");
    // 関数の変数は呼び出し元から見えない
    assert!(interp.variable("r").is_none());
    let outcome = interp.eval("opt(1, 2, 3)");
    assert!(outcome.error.unwrap().message.contains("引数が多すぎます"));
}

#[test]
fn file_changes_are_picked_up() {
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("val.m", "function r = val\nr = 1;\n")]);
    assert_eq!(run_in(&mut interp, "disp(val)"), "     1\n");
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(dir.join("val.m"), "function r = val\nr = 2;\nend\n").unwrap();
    // 更新日時が同じ秒でも変わるように、もう一度書く
    let file = std::fs::File::options().write(true).open(dir.join("val.m")).unwrap();
    file.set_modified(std::time::SystemTime::now() + Duration::from_secs(5)).unwrap();
    assert_eq!(run_in(&mut interp, "disp(val)"), "     2\n");
}

#[test]
fn error_location_and_stack() {
    let inner = "function inner(x)\nif x > 1\n  error('大きすぎます');\nend\n";
    let outer = "function outer\ny = 2;\ninner(y);\n";
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("inner.m", inner), ("outer.m", outer)]);
    let error = interp.eval("a = 1;\nouter").error.unwrap();
    assert_eq!(error.message, "大きすぎます");
    let location = error.location.clone().unwrap();
    assert!(location.file.unwrap().ends_with("inner.m"));
    assert_eq!((location.line, location.function.as_deref()), (3, Some("inner")));
    let lines: Vec<(Option<String>, usize)> =
        error.stack.iter().map(|l| (l.file.as_ref().map(|f| f.rsplit(['/', '\\']).next().unwrap().to_string()), l.line)).collect();
    assert_eq!(lines, [(Some("outer.m".to_string()), 3), (None, 2)]);

    // ファイルの構文の誤りも、ファイルと行を示す
    std::fs::write(dir.join("broken.m"), "x = 1;\ny = (2;\n").unwrap();
    let error = interp.eval("broken").error.unwrap();
    let location = error.location.clone().unwrap();
    assert!(location.file.unwrap().ends_with("broken.m"));
    assert_eq!(location.line, 2);
}

#[test]
fn anonymous_functions_and_handles() {
    assert_eq!(run("a = 2; f = @(x) a*x + 1; a = 100; f(3)"), "ans =\n\n     7\n\n");
    assert_eq!(run("f = @(x, y) x.^2 + y; f([1 2 3], 1)"), "ans =\n\n     2     5    10\n\n");
    assert_eq!(run("g = @sin; g(0)"), "ans =\n\n     0\n\n");
    assert_eq!(run("f = @(x) x^2;"), "");
    assert_eq!(run("f = @(x) x^2"), "f =\n\n  function_handle with value:\n\n    @(x) x^2\n\n");
    assert_eq!(run("feval(@(x) x + 1, 1)"), "ans =\n\n     2\n\n");
    assert_eq!(run("feval('max', [3 7 5])"), "ans =\n\n     7\n\n");
    assert_eq!(run("arrayfun(@(k) k^2, [1 2; 3 4])"), "ans =\n\n     1     4\n     9    16\n\n");
    assert_eq!(run("disp(func2str(@(t) exp(-t)))"), "@(t) exp(-t)\n");
    assert_eq!(run("h = str2func('@(x) 3*x'); h(2)"), "ans =\n\n     6\n\n");
    assert_eq!(run("[m, i] = feval(@max, [4 8 2]); disp([m i])"), "     8     2\n");
    // 関数ハンドルを返す関数
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("adder.m", "function f = adder(n)\nf = @(x) x + n;\n")]);
    assert_eq!(run_in(&mut interp, "add5 = adder(5); add5(1)"), "ans =\n\n     6\n\n");
}

#[test]
fn handle_to_local_function() {
    let src = "r = apply(@helper, 4)\nfunction y = apply(f, x)\n y = f(x);\nend\nfunction y = helper(x)\n y = x * 10;\nend\n";
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("useh.m", src)]);
    assert_eq!(run_in(&mut interp, "useh"), "r =\n\n    40\n\n");
}

#[test]
fn recursion_limit() {
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("forever.m", "function forever\nforever();\n")]);
    assert!(interp.eval("forever").error.unwrap().message.contains("深すぎます"));
}

#[test]
fn interrupt() {
    let mut interp = Interp::new();
    let flag = interp.interrupt_flag();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        flag.store(true, Ordering::Relaxed);
    });
    let error = interp.eval("n = 0; while true, n = n + 1; end").error.unwrap();
    stopper.join().unwrap();
    assert!(error.interrupted);
    // 中断は try では受けない。次の入力は普通に動く
    assert_eq!(run_in(&mut interp, "disp(1)"), "     1\n");
    assert!(interp.variable("n").is_some());
}

#[test]
fn printing() {
    assert_eq!(run("fprintf('%d: %.2f\\n', [1 2; 0.5 0.25])"), "1: 0.50\n2: 0.25\n");
    assert_eq!(run("fprintf('合計 = %g\\n', 10/4)"), "合計 = 2.5\n");
    assert_eq!(run("s = sprintf('%03d', 7)"), "s =\n\n    '007'\n\n");
    assert_eq!(run("disp(['x = ' num2str(pi)])"), "x = 3.1416\n");
    assert_eq!(run("disp(num2str([1 2 3]))"), "1  2  3\n");
    assert_eq!(run("disp(mat2str([1 2; 3 4.5]))"), "[1 2;3 4.5]\n");
    assert_eq!(run("disp(upper(strrep('a-b', '-', '+')))"), "A+B\n");
    assert_eq!(run("strcmp('ab', 'ab') && ~strcmp('ab', 'abc')"), "ans =\n\n  logical\n\n   1\n\n");
    assert_eq!(run("str2double(' 2.5 ') + str2num('[1 2]')"), "ans =\n\n    3.5000    4.5000\n\n");
}

#[test]
fn matrix_functions() {
    assert_eq!(run("magic(3)"), "ans =\n\n     8     1     6\n     3     5     7\n     4     9     2\n\n");
    for n in [4, 5, 6, 8, 10] {
        // 行・列・対角の和がそろう
        let src = format!("M = magic({n}); s = sum(M); disp(all(s == s(1)) && all(sum(M, 2)' == s(1)) && sum(diag(M)) == s(1) && sum(diag(fliplr(M))) == s(1))");
        assert_eq!(run(&src), "   1\n", "magic({n})");
    }
    assert_eq!(run("[s, i] = sort([3 1 2], 'descend'); disp([s; i])"), "     3     2     1\n     1     3     2\n");
    assert_eq!(run("disp(find([0 1 0 1]))"), "     2     4\n");
    assert_eq!(run("disp(unique([3 1 3 2 1]))"), "     1     2     3\n");
    assert_eq!(run("disp(cumsum(1:4))"), "     1     3     6    10\n");
    assert_eq!(run("disp(reshape(1:6, 2, []))"), "     1     3     5\n     2     4     6\n");
    assert_eq!(run("disp(repmat([1 2], 2, 2))"), "     1     2     1     2\n     1     2     1     2\n");
    assert_eq!(run("disp(diag([1 2]))"), "     1     0\n     0     2\n");
    assert_eq!(run("disp(any([0 0 1]) + all([1 1 0]))"), "     1\n");
    assert_eq!(run("rng(1); a = rand(1, 3); rng(1); b = rand(1, 3); isequal(a, b)"), "ans =\n\n  logical\n\n   1\n\n");
}

#[test]
fn textbook_script() {
    // 教科書にあるような、ループで数列を計算してグラフに描くスクリプト
    let src = "% フィボナッチ数列\nN = 10;\nf = zeros(1, N);\nf(1) = 1; f(2) = 1;\nfor k = 3:N\n    f(k) = f(k-1) + f(k-2);\nend\nfprintf('f(%d) = %d\\n', N, f(N));\nplot(1:N, f, 'o-');\ntitle('Fibonacci');\n";
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("fib.m", src)]);
    let outcome = interp.eval("fib");
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(text(&outcome.output), "f(10) = 55\n");
    assert_eq!(interp.figure(1).unwrap().current_axes().title, "Fibonacci");
}

// 性能の目安（仕様書 13.1: for k = 1:1e6 の足し算と代入で 1 秒以内、1000×1000 の行列の積で 0.2 秒以内）。
// cargo test --release -p modelab-lang --test language -- --ignored --nocapture で測る
#[test]
#[ignore]
fn loop_performance() {
    let mut interp = Interp::new();
    let start = std::time::Instant::now();
    run_in(&mut interp, "s = 0; for k = 1:1e6, s = s + k; end");
    let simple = start.elapsed();
    let start = std::time::Instant::now();
    run_in(&mut interp, "v = zeros(1, 1e5); for k = 1:1e5, v(k) = sin(k) * 2; end");
    let indexed = start.elapsed();
    run_in(&mut interp, "A = rand(1000); B = rand(1000);");
    let start = std::time::Instant::now();
    run_in(&mut interp, "C = A * B;");
    let product = start.elapsed();
    println!("1e6 回の足し算: {simple:?}、1e5 回の添字への代入と関数の呼び出し: {indexed:?}、1000×1000 の行列の積: {product:?}");
    assert!(simple.as_secs_f64() < 1.0);
    assert!(product.as_secs_f64() < 0.2);
}

#[test]
fn streaming_output() {
    use std::sync::{Arc, Mutex};
    let received: Arc<Mutex<Vec<Output>>> = Arc::default();
    let mut interp = Interp::new();
    let sink = received.clone();
    interp.set_output_sink(Some(Box::new(move |chunk| sink.lock().unwrap().extend(chunk))));
    // 送る間隔（50 ミリ秒）より長く待つ間に出した出力は、実行の途中で届く
    let outcome = interp.eval("disp(1); pause(0.12); disp(2)");
    let streamed = text(&received.lock().unwrap());
    assert!(streamed.starts_with("     1\n"), "{streamed:?}");
    assert_eq!(streamed + &text(&outcome.output), "     1\n     2\n");
    // clc は、送った出力も消す合図を送る
    received.lock().unwrap().clear();
    interp.eval("disp(3); pause(0.06); clc; disp(4)");
    assert!(received.lock().unwrap().contains(&Output::Clear));
}

#[test]
fn completions_and_syntax_check() {
    let dir = temp_dir();
    let mut interp = interp_in(&dir, &[("myscript.m", "x = 1;\n")]);
    interp.eval("mydata = 1; myval = 2;");
    let names = interp.completions("my");
    assert_eq!(names, ["mydata", "myscript", "myval"]);
    assert!(interp.completions("lins").contains(&"linspace".to_string()));
    assert!(modelab_lang::check_syntax("x = 1;\nfor k = 1:3\n  y = k;\nend\n").is_none());
    let error = modelab_lang::check_syntax("x = 1;\ny = (2 + ;\n").unwrap();
    assert_eq!(error.location.as_ref().unwrap().line, 2);
}

#[test]
fn shift_jis_files() {
    let dir = temp_dir();
    let (bytes, _, _) = encoding_rs::SHIFT_JIS.encode("% 日本語のコメント\nmsg = '漢字';\n");
    std::fs::write(dir.join("sjis.m"), &bytes).unwrap();
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    assert_eq!(run_in(&mut interp, "sjis; disp(msg)"), "漢字\n");
}

#[test]
fn exit_requests_quit() {
    // exit・quit は、後ろの文を実行せず（try でも受けない）、画面に終了を頼む。エラーとしては見せない
    let mut interp = Interp::new();
    let outcome = interp.eval("x = 1; exit; x = 2;");
    assert!(outcome.exit && outcome.error.is_none());
    let outcome = interp.eval("y = x");
    assert!(!outcome.exit, "終了の頼みは、次の実行に持ち越さない");
    assert!(outcome.error.is_none());
    assert_eq!(interp.eval("disp(x)").output.len(), 1);
    let outcome = interp.eval("try\n quit\ncatch\n z = 1;\nend\nw = 1;");
    assert!(outcome.exit && outcome.error.is_none());
    assert!(interp.eval("exist('z') + exist('w')").output.iter().any(|o| matches!(o, Output::Text(t) if t.contains("0"))));
    assert!(interp.eval("exit(0)").exit);
    assert!(interp.eval("exit force").exit);
}
