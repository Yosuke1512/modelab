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
    assert_eq!(interp.figure(1).unwrap().title, "Fibonacci");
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
