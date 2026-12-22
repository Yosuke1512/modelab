// 複素数・線形代数・多項式・数値計算のテスト（フェーズ 1 の段階 2）。
// 数値の比較は、言語の中で誤差を求めて「1」（真）と表示されるかで確かめる。

use modelab_lang::{Interp, Output};

fn run(src: &str) -> String {
    let outcome = Interp::new().eval(src);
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

fn error(src: &str) -> String {
    Interp::new().eval(src).error.unwrap_or_else(|| panic!("{src} はエラーにならない")).message.clone()
}

/// src の最後の式（論理値。ans に入る）が真か
fn holds(src: &str) {
    assert_eq!(run(&format!("{src};\ndisp(all(all(ans)))")), "   1\n", "{src}");
}

#[test]
fn complex_display() {
    assert_eq!(run("z = 3 + 4i"), "z =\n\n   3.0000 + 4.0000i\n\n");
    assert_eq!(run("[1+2i, 3-4i]"), "ans =\n\n   1.0000 + 2.0000i   3.0000 - 4.0000i\n\n");
    assert_eq!(run("sqrt(-1)"), "ans =\n\n   0.0000 + 1.0000i\n\n");
    assert_eq!(run("exp(1i*pi)"), "ans =\n\n  -1.0000 + 0.0000i\n\n");
    assert_eq!(run("(1+2i)*(3-1i)"), "ans =\n\n   5.0000 + 5.0000i\n\n");
    // 虚部が消えれば実数に戻る
    assert_eq!(run("(1+2i) + (1-2i)"), "ans =\n\n     2\n\n");
    assert_eq!(run("disp(2j)"), "   0.0000 + 2.0000i\n");
    let mut interp = Interp::new();
    interp.eval("z = [1+2i 3];");
    assert_eq!(interp.variables()[0].value, "[1+2i,3+0i]");
}

#[test]
fn complex_operations() {
    holds("abs(3+4i) == 5");
    holds("real(3+4i) == 3 && imag(3+4i) == 4");
    holds("abs(angle(1i) - pi/2) < 1e-15");
    holds("isequal(conj(1+2i), 1-2i)");
    // ' は共役転置、.' は転置
    holds("isequal([1+2i; 3]', [1-2i, 3]) && isequal([1+2i; 3].', [1+2i, 3])");
    holds("abs((-8)^(1/3) - (1 + sqrt(3)*1i)) < 1e-12");
    holds("abs(log(-1) - pi*1i) < 1e-15");
    holds("abs(asin(2) - (pi/2 - 1.316957896924816i)) < 1e-12");
    holds("abs(acos(2) - 1.316957896924816i) < 1e-12");
    holds("isequal(complex(1, 2), 1 + 2i)");
    holds("isreal(1 + 0i) && ~isreal(1 + 1i)");
    holds("sum([1+1i, 2-3i]) == 3 - 2i");
    holds("max([1, -3i, 2]) == -3i");
    holds("isequal(sort([3, 1i, -2]), [1i, -2, 3])");
    // 添字と連結
    holds("z = [1 2 3]; z(2) = 5i; isequal(z, [1 5i 3])");
    holds("z = [1i 2]; z(1) = 7; isreal(z)");
    holds("v = [1i; 2]; isequal(v(2), 2)");
    holds("abs(det([1 1i; -1i 2]) - 1) < 1e-12");
    holds("norm(inv([2 1i; 0 1]) * [2 1i; 0 1] - eye(2)) < 1e-12");
    assert!(error("mod(1+2i, 2)").contains("複素数に対応していません"));
    assert!(error("x = [1 2 3]; x(1i)").contains("複素数"));
}

#[test]
fn eigenvalues() {
    assert_eq!(run("eig([2 0; 0 3])"), "ans =\n\n     2\n     3\n\n");
    holds("e = sort(eig([0 1; -2 -3])); norm(e - [-2; -1]) < 1e-12");
    holds("e = eig([0 1; -1 0]); norm(sort(imag(e)) - [-1; 1]) < 1e-12 && all(abs(real(e)) < 1e-12)");
    holds("A = [4 1 2; 0 3 1; 1 0 2]; [V, D] = eig(A); norm(A*V - V*D) < 1e-10");
    // 対称行列の固有値は実数で、小さい順
    holds("[V, D] = eig([2 1; 1 2]); isequal(diag(D)', [1 3]) && norm(V'*V - eye(2)) < 1e-12");
}

#[test]
fn decompositions() {
    holds("isequal(svd([3 0; 0 4]), [4; 3])");
    holds("A = magic(4); [U, S, V] = svd(A); norm(U*S*V' - A) < 1e-10");
    holds("rank(magic(4)) == 3 && rank(eye(3)) == 3");
    holds("norm([3 4]) == 5 && norm(magic(3), 1) == 15 && norm(magic(3), Inf) == 15");
    holds("abs(norm([1 2; 3 4]) - 5.464985704219043) < 1e-12 && abs(norm([1 2; 3 4], 'fro') - sqrt(30)) < 1e-12");
    holds("N = null([1 1; 1 1]); isequal(size(N), [2 1]) && norm([1 1; 1 1]*N) < 1e-12");
    holds("A = [1 2; 2 4; 3 6]; norm(A*pinv(A)*A - A) < 1e-10");
    holds("A = [2 1 1; 4 3 3; 8 7 9]; [L, U, P] = lu(A); norm(P*A - L*U) < 1e-12");
    holds("A = [2 1 1; 4 3 3; 8 7 9]; [L, U] = lu(A); norm(L*U - A) < 1e-12");
    holds("A = [1 2; 3 4; 5 6]; [Q, R] = qr(A); norm(Q*R - A) < 1e-12 && norm(Q'*Q - eye(3)) < 1e-12");
    holds("A = [1 2; 3 4; 5 6]; [Q, R] = qr(A, 'econ'); isequal(size(Q), [3 2]) && norm(Q*R - A) < 1e-12");
    holds("R = chol([4 2; 2 3]); norm(R'*R - [4 2; 2 3]) < 1e-12 && R(2, 1) == 0");
    assert!(error("chol([1 2; 2 1])").contains("正定値"));
    holds("isequal(expm(zeros(2)), eye(2))");
    holds("norm(expm([0 1; 0 0]) - [1 1; 0 1]) < 1e-12");
    holds("norm(expm([0 -pi; pi 0]) + eye(2)) < 1e-10");
    holds("norm(expm([1 2; 3 4]) - [51.968956198705 74.736564567003; 112.104846850505 164.073803049210]) < 1e-9");
    // 正方でない行列の \ は最小二乗解
    holds("x = [1 1; 1 2; 1 3] \\ [1; 2; 2]; norm(x - [2/3; 1/2]) < 1e-12");
}

#[test]
fn polynomials() {
    holds("norm(sort(roots([1 -3 2])) - [1; 2]) < 1e-12");
    holds("r = roots([1 0 1]); norm(sort(imag(r)) - [-1; 1]) < 1e-12");
    holds("r = roots([1 -6 11 -6 0 0]); norm(sort(r) - [0; 0; 1; 2; 3]) < 1e-10");
    holds("isequal(poly([1 2]), [1 -3 2])");
    holds("p = poly([1i -1i]); isequal(p, [1 0 1]) && isreal(p)");
    holds("norm(poly([2 1; 1 2]) - [1 -4 3]) < 1e-12");
    holds("isequal(polyval([1 2 3], [0 1 2]), [3 6 11])");
    holds("isequal(conv([1 1], [1 -1]), [1 0 -1])");
    holds("[q, r] = deconv([1 0 -1], [1 1]); isequal(q, [1 -1]) && all(r == 0)");
    holds("[q, r] = deconv([1 2 3], [1 1]); isequal(q, [1 1]) && isequal(r, [0 0 2])");
    holds("p = polyfit(1:5, 2*(1:5) + 1, 1); norm(p - [2 1]) < 1e-12");
    holds("p = polyfit([0 1 2 3], [1 2 5 10], 2); norm(p - [1 0 1]) < 1e-12");
    holds("isequal(polyder([1 2 3]), [2 2])");
    holds("isequal(polyder([1 1], [1 -1]), [2 0])");
    holds("isequal(polyint([3 2 1]), [1 1 1 0])");
}

#[test]
fn root_finding_and_optimization() {
    holds("abs(fzero(@(x) x^2 - 2, 1) - sqrt(2)) < 1e-12");
    holds("abs(fzero(@cos, [1 2]) - pi/2) < 1e-12");
    holds("[x, fx] = fzero(@(t) t^3 - t - 1, 1.5); abs(fx) < 1e-12");
    assert!(error("fzero(@(x) x^2 + 1, [-1 1])").contains("符号が同じ"));
    holds("x = fminsearch(@(v) (v(1) - 1)^2 + (v(2) - 2)^2, [0 0]); norm(x - [1 2]) < 1e-3");
    // ローゼンブロック関数
    holds("[x, f] = fminsearch(@(v) 100*(v(2) - v(1)^2)^2 + (1 - v(1))^2, [-1.2 1]); norm(x - [1 1]) < 1e-3 && f < 1e-6");
}

#[test]
fn integrals() {
    holds("abs(integral(@(x) sin(x), 0, pi) - 2) < 1e-10");
    holds("abs(integral(@(x) x.^2, 0, 3) - 9) < 1e-10");
    holds("abs(integral(@(x) exp(-x.^2), -Inf, Inf) - sqrt(pi)) < 1e-8");
    holds("abs(integral(@(x) 1./x.^2, 1, Inf) - 1) < 1e-8");
    holds("abs(integral(@(x) exp(x), -Inf, 0) - 1) < 1e-8");
    holds("abs(integral(@(x) x, 2, 0) + 2) < 1e-12");
    holds("abs(integral(@(x) 1./sqrt(x), 0, 1) - 2) < 1e-5");
    holds("abs(integral(@(x) exp(1i*x), 0, pi) - 2i) < 1e-10");
    holds("abs(integral(@(x) cos(x), 0, 1, 'RelTol', 1e-12) - sin(1)) < 1e-12");
    assert!(error("integral(@(x) x^2, 0, 1)").contains("ベクトルを受けて"));
}
