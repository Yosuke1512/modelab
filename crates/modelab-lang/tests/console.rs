// コンソールに打った入力と、表示される文字を比べる。表示の形は MATLAB（format short、loose）に合わせる。

use modelab_lang::{FigureEvent, Interp, Output};

fn text(output: &[Output]) -> String {
    output
        .iter()
        .map(|o| match o {
            Output::Text(t) | Output::Warning(t) => t.as_str(),
            Output::Clear => "",
        })
        .collect()
}

fn run(src: &str) -> String {
    let outcome = Interp::new().eval(src);
    assert!(outcome.error.is_none(), "{src}: {:?}", outcome.error);
    text(&outcome.output)
}

fn error(src: &str) -> String {
    Interp::new().eval(src).error.unwrap_or_else(|| panic!("{src} はエラーにならない")).message.clone()
}

#[test]
fn matrix_product() {
    assert_eq!(run("A = [1 2; 3 4]; A*A"), "ans =\n\n     7    10\n    15    22\n\n");
}

#[test]
fn scalars() {
    assert_eq!(run("x = 5"), "x =\n\n     5\n\n");
    assert_eq!(run("pi"), "ans =\n\n    3.1416\n\n");
    assert_eq!(run("-pi"), "ans =\n\n   -3.1416\n\n");
    assert_eq!(run("1234.5"), "ans =\n\n   1.2345e+03\n\n");
    assert_eq!(run("1e-5"), "ans =\n\n   1.0000e-05\n\n");
    assert_eq!(run("1/0"), "ans =\n\n   Inf\n\n");
    assert_eq!(run("0/0"), "ans =\n\n   NaN\n\n");
}

#[test]
fn format_long_and_compact() {
    assert_eq!(run("format long; pi"), "ans =\n\n   3.141592653589793\n\n");
    assert_eq!(run("format compact\nx = 2"), "x =\n     2\n");
}

#[test]
fn fractional_matrix_and_scale() {
    assert_eq!(run("[1.5 2.25]"), "ans =\n\n    1.5000    2.2500\n\n");
    assert_eq!(run("[1000.5 2]"), "ans =\n\n   1.0e+03 *\n\n    1.0005    0.0020\n\n");
}

#[test]
fn ranges_and_empty() {
    assert_eq!(run("x = 1:5"), "x =\n\n     1     2     3     4     5\n\n");
    assert_eq!(run("0:0.25:1"), "ans =\n\n         0    0.2500    0.5000    0.7500    1.0000\n\n");
    assert_eq!(run("5:-2:1"), "ans =\n\n     5     3     1\n\n");
    assert_eq!(run("1:0"), "ans =\n\n  1×0 empty double row vector\n\n");
    assert_eq!(run("x = []"), "x =\n\n     []\n\n");
}

#[test]
fn operator_precedence() {
    assert_eq!(run("-2^2"), "ans =\n\n    -4\n\n");
    assert_eq!(run("2^-1"), "ans =\n\n    0.5000\n\n");
    assert_eq!(run("2^3^2"), "ans =\n\n    64\n\n");
    assert_eq!(run("1 + 2 * 3"), "ans =\n\n     7\n\n");
    assert_eq!(run("1:3 + 1"), "ans =\n\n     1     2     3     4\n\n");
}

#[test]
fn spaces_in_matrix() {
    assert_eq!(run("[1 -2]"), "ans =\n\n     1    -2\n\n");
    assert_eq!(run("[1 - 2]"), "ans =\n\n    -1\n\n");
    assert_eq!(run("a = [1 2]; [a' a']"), "ans =\n\n     1     1\n     2     2\n\n");
    assert_eq!(run("[1 2\n3 4]"), "ans =\n\n     1     2\n     3     4\n\n");
}

#[test]
fn implicit_expansion_and_elementwise() {
    assert_eq!(run("[1 2 3] + [10; 20]"), "ans =\n\n    11    12    13\n    21    22    23\n\n");
    assert_eq!(run("[1 2 3] .* [4 5 6]"), "ans =\n\n     4    10    18\n\n");
    assert_eq!(run("[1 2 3] .^ 2"), "ans =\n\n     1     4     9\n\n");
    assert!(error("[1 2 3] + [1 2]").contains("大きさが合いません"));
    assert!(error("[1 2 3] * [4 5 6]").contains("「.*」"));
}

#[test]
fn transpose_and_solve() {
    assert_eq!(run("[1 2 3]'"), "ans =\n\n     1\n     2\n     3\n\n");
    assert_eq!(run("A = [4 3; 2 1]; b = [10; 4]; A \\ b"), "ans =\n\n     1\n     2\n\n");
    assert_eq!(run("[2 1; 1 3] \\ [1; 2]"), "ans =\n\n    0.2000\n    0.6000\n\n");
    assert_eq!(run("inv([2 0; 0 4])"), "ans =\n\n    0.5000         0\n         0    0.2500\n\n");
    assert_eq!(run("det([0.5 1; 1 3])"), "ans =\n\n    0.5000\n\n");
    assert_eq!(run("[1 1; 1 1]^3"), "ans =\n\n     4     4\n     4     4\n\n");
    assert!(run("inv([1 2; 2 4])").starts_with("警告: 行列が特異"));
}

#[test]
fn comparisons_and_logical() {
    assert_eq!(run("3 > 2"), "ans =\n\n  logical\n\n   1\n\n");
    assert_eq!(run("[1 2 3] > 1"), "ans =\n\n  1×3 logical array\n\n   0   1   1\n\n");
    assert_eq!(run("~[1 0]"), "ans =\n\n  1×2 logical array\n\n   0   1\n\n");
    assert_eq!(run("x = 0; x ~= 0 || 1/x > 0"), "ans =\n\n  logical\n\n   1\n\n");
    assert!(error("[1 2] && 1").contains("スカラーの論理値"));
}

#[test]
fn indexing() {
    let setup = "A = [1 2 3; 4 5 6];";
    assert_eq!(run(&format!("{setup} A(2, 3)")), "ans =\n\n     6\n\n");
    assert_eq!(run(&format!("{setup} A(end, :)")), "ans =\n\n     4     5     6\n\n");
    assert_eq!(run(&format!("{setup} A(:, end)")), "ans =\n\n     3\n     6\n\n");
    assert_eq!(run(&format!("{setup} A(4)")), "ans =\n\n     5\n\n");
    assert_eq!(run(&format!("{setup} A(:)'")), "ans =\n\n     1     4     2     5     3     6\n\n");
    assert_eq!(run("v = 10:10:50; v([1 end])"), "ans =\n\n    10    50\n\n");
    assert_eq!(run("v = 10:10:50; v(v > 25)"), "ans =\n\n    30    40    50\n\n");
    assert!(error(&format!("{setup} A(3, 1)")).contains("行の添字が範囲外です: 3"));
    assert!(error("v = 1:3; v(0)").contains("正の整数"));
}

#[test]
fn indexed_assignment() {
    assert_eq!(run("v = 1:3; v(5) = 9"), "v =\n\n     1     2     3     0     9\n\n");
    assert_eq!(run("A = eye(2); A(3, 3) = 7"), "A =\n\n     1     0     0\n     0     1     0\n     0     0     7\n\n");
    assert_eq!(run("A = zeros(2); A(:, 1) = [5; 6]"), "A =\n\n     5     0\n     6     0\n\n");
    assert_eq!(run("B(2, 3) = 1"), "B =\n\n     0     0     0\n     0     0     1\n\n");
    assert_eq!(run("v = []; v(end+1) = 4; v(end+1) = 5"), "v =\n\n     4     5\n\n");
}

#[test]
fn deletion() {
    assert_eq!(run("v = 1:5; v([2 4]) = []"), "v =\n\n     1     3     5\n\n");
    assert_eq!(run("A = [1 2; 3 4; 5 6]; A(2, :) = []"), "A =\n\n     1     2\n     5     6\n\n");
    assert!(error("A = [1 2; 3 4]; A(1, 1) = []").contains("行か列の全体"));
}

#[test]
fn multiple_outputs() {
    assert_eq!(run("[r, c] = size(zeros(2, 3))"), "r =\n\n     2\n\nc =\n\n     3\n\n");
    assert_eq!(run("[m, i] = max([3 9 4])"), "m =\n\n     9\n\ni =\n\n     2\n\n");
    assert_eq!(run("[~, i] = min([3 9 1]); i"), "i =\n\n     3\n\n");
}

#[test]
fn functions() {
    assert_eq!(run("sum([1 2; 3 4])"), "ans =\n\n     4     6\n\n");
    assert_eq!(run("sum([1 2; 3 4], 2)"), "ans =\n\n     3\n     7\n\n");
    assert_eq!(run("mean([1 2 3 4])"), "ans =\n\n    2.5000\n\n");
    assert_eq!(run("size(ones(2, 3))"), "ans =\n\n     2     3\n\n");
    assert_eq!(run("linspace(0, 1, 3)"), "ans =\n\n         0    0.5000    1.0000\n\n");
    assert_eq!(run("mod(-1, 3)"), "ans =\n\n     2\n\n");
    assert_eq!(run("class('a')"), "ans =\n\n    'char'\n\n");
    assert_eq!(run("sqrt(-4)"), "ans =\n\n   0.0000 + 2.0000i\n\n");
    assert!(error("foo(1)").contains("「foo」が定義されていません"));
}

#[test]
fn strings_and_disp() {
    assert_eq!(run("s = 'hello'"), "s =\n\n    'hello'\n\n");
    assert_eq!(run("disp('hi')"), "hi\n");
    assert_eq!(run("disp([1 2])"), "     1     2\n");
    assert_eq!(run("['ab' 'cd']"), "ans =\n\n    'abcd'\n\n");
    assert_eq!(run("disp 'a b'"), "a b\n");
}

#[test]
fn ans_and_variables() {
    let mut interp = Interp::new();
    interp.eval("x = 3; x + 1;");
    let names: Vec<String> = interp.variables().into_iter().map(|v| v.name).collect();
    assert_eq!(names, ["ans", "x"]);
    assert_eq!(interp.variables()[0].value, "4");
    interp.eval("clear x");
    assert_eq!(interp.variables().len(), 1);
    interp.eval("A = [1 2; 3 4];");
    let a = interp.variables().into_iter().find(|v| v.name == "A").unwrap();
    assert_eq!((a.size.as_str(), a.value.as_str(), a.class.as_str()), ("2×2", "[1,2;3,4]", "double"));
}

#[test]
fn statements_before_error_run() {
    let mut interp = Interp::new();
    let outcome = interp.eval("a = 1\nb = undefined_name\nc = 3");
    assert_eq!(text(&outcome.output), "a =\n\n     1\n\n");
    let error = outcome.error.unwrap();
    assert!(error.message.contains("undefined_name"));
    assert_eq!(error.span.map(|s| s.start), Some(6));
    assert!(interp.variable("a").is_some() && interp.variable("c").is_none());
}

#[test]
fn parse_errors_run_nothing() {
    let mut interp = Interp::new();
    let outcome = interp.eval("a = 1\nb = (2");
    assert!(outcome.output.is_empty());
    assert!(outcome.error.unwrap().message.contains("閉じていません"));
    assert!(interp.variable("a").is_none());
    assert!(error("for k = 1:3").contains("「for」に対応する「end」がありません"));
}

#[test]
fn clc_clears_console() {
    let outcome = Interp::new().eval("x = 1\nclc\ny = 2");
    assert!(outcome.clear_console);
    assert_eq!(text(&outcome.output), "y =\n\n     2\n\n");
}

#[test]
fn plot_and_figures() {
    let mut interp = Interp::new();
    let outcome = interp.eval("t = 0:0.5:1; plot(t, t.^2, 'r--')");
    assert!(outcome.error.is_none());
    assert_eq!(outcome.figures, [FigureEvent::Updated { id: 1 }]);
    let figure = interp.figure(1).unwrap().current_axes();
    assert_eq!(figure.series.len(), 1);
    assert_eq!(figure.series[0].y, [0.0, 0.25, 1.0]);
    assert_eq!(figure.series[0].style.color.as_deref(), Some("r"));

    // hold on で線を足す。title は今の図に付く
    interp.eval("hold on; plot([1 2 3]); title('two')");
    let figure = interp.figure(1).unwrap().current_axes();
    assert_eq!((figure.series.len(), figure.title.as_str()), (2, "two"));
    assert_eq!(figure.series[1].x, [1.0, 2.0, 3.0]);

    // 行列は列ごとに 1 本
    let outcome = interp.eval("figure(2); plot([1 2; 3 4; 5 6])");
    assert_eq!(outcome.figures, [FigureEvent::Updated { id: 2 }]);
    assert_eq!(interp.figure(2).unwrap().current_axes().series.len(), 2);

    let outcome = interp.eval("close all");
    assert_eq!(outcome.figures, [FigureEvent::Closed { id: 1 }, FigureEvent::Closed { id: 2 }]);
    assert!(interp.figure(1).is_none());
    assert!(Interp::new().eval("plot(1:3, 1:2)").error.unwrap().message.contains("長さが合いません"));
}
