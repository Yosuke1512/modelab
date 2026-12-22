// 伝達関数のテスト（フェーズ 2）。参照値は SciPy（scipy.signal）で求めたもの。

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
fn display() {
    assert_eq!(run("G = tf(1, [1 2 1])"), "G =\n\n        1\n  -------------\n  s^2 + 2 s + 1\n\n連続時間の伝達関数\n\n");
    assert_eq!(
        run("G = tf([2 -1], [1 0.5], 0.1)"),
        "G =\n\n  2 z - 1\n  -------\n  z + 0.5\n\nサンプル時間: 0.1 秒\n離散時間の伝達関数\n\n"
    );
    assert_eq!(run("s = tf('s')"), "s =\n\n  s\n\n連続時間の伝達関数\n\n");
    assert_eq!(run("K = tf(3)"), "K =\n\n  3\n\n静的なゲイン\n\n");
    let mut interp = Interp::new();
    interp.eval("G = tf([1 3], [1 3 2]);");
    let g = &interp.variables()[0];
    assert_eq!((g.class.as_str(), g.size.as_str(), g.value.as_str()), ("tf", "1×1", "(s+3)/(s^2+3s+2)"));
}

#[test]
fn arithmetic() {
    // ロードマップの例: feedback(2*G, 1) = 2/(s^2+2s+3)
    holds("G = tf(1, [1 2 1]); T = feedback(2*G, 1); isequal(T.num, 2) && isequal(T.den, [1 2 3])");
    // tf('s') から組み立てる
    holds("s = tf('s'); G = 1/(s^2 + 2*s + 1); isequal(G.num, 1) && isequal(G.den, [1 2 1])");
    holds("s = tf('s'); G = (s + 1)/(s*(s + 2)); isequal(G.num, [1 1]) && isequal(G.den, [1 2 0])");
    // 分母が同じなら分子どうしを足し、違えば通分する（約分しない）
    holds("G = tf(1, [1 1]) + tf(2, [1 1]); isequal(G.num, 3) && isequal(G.den, [1 1])");
    holds("G = tf(1, [1 1]) - tf(1, [1 2]); isequal(G.num, [0 1]) || isequal(G.num, 1)");
    holds("G = tf(1, [1 1]) - tf(1, [1 2]); isequal(G.den, [1 3 2])");
    holds("G = tf(1, [1 1])^2; isequal(G.den, [1 2 1])");
    holds("G = tf(1, [1 1])^-1; isequal(G.num, [1 1]) && isequal(G.den, 1)");
    holds("G = -tf(1, [1 1]); isequal(G.num, -1)");
    holds("G = 2 \\ tf(4, [1 1]); isequal(G.num, 4) && isequal(G.den, [2 2])");
    holds("G = series(tf(1, [1 1]), tf(2, [1 3])); isequal(G.num, 2) && isequal(G.den, [1 4 3])");
    holds("G = parallel(tf(1, [1 1]), 1); isequal(G.num, [1 2]) && isequal(G.den, [1 1])");
    holds("G = feedback(tf(1, [1 0]), tf(1, [1 1]), +1); isequal(G.num, [1 1]) && isequal(G.den, [1 1 -1])");
    // 離散時間
    holds("z = tf('z', 0.1); G = 0.5/(z - 0.5); isdt(G) && G.Ts == 0.1 && isequal(G.den, [1 -0.5])");
    holds("G = tf(1, [1 1], 0); isct(G)");
    // 添字は自分自身、isequal で比べられる
    holds("G = tf(1, [1 1]); isequal(G(1), G) && isequal(G(1, 1), G)");
    // tfdata
    holds("[n, d, Ts] = tfdata(tf([1 2], [1 3 5], 0.5), 'v'); isequal(n, [1 2]) && isequal(d, [1 3 5]) && Ts == 0.5");
    // zpk
    holds("G = zpk(-1, [-2+1i, -2-1i], 3); isequal(G.num, [3 3]) && max(abs(G.den - [1 4 5])) < 1e-12");
    holds("G = zpk([], [0 -1], 1); isequal(G.num, 1) && isequal(G.den, [1 1 0])");
    holds("strcmp(class(tf(1, [1 1])), 'tf')");
}

#[test]
fn errors() {
    assert!(error("tf(1, [1 1]) + tf(1, [1 1], 0.1)").contains("連続時間と離散時間"));
    assert!(error("tf(1, [1 1], 0.1) * tf(1, [1 1], 0.2)").contains("サンプル時間の違う"));
    assert!(error("tf(1, 0)").contains("分母が 0"));
    assert!(error("tf(1, [1 1], -1)").contains("サンプル時間は正"));
    assert!(error("tf(1, [1 1]) + [1 2]").contains("1×2"));
    assert!(error("tf(1, [1 1])^0.5").contains("整数"));
    assert!(error("G = tf(1, [1 1]); G.foo").contains("num、den、Ts"));
    assert!(error("G = tf(1, [1 1]); G(2)").contains("範囲"));
    assert!(error("tf('z')").contains("サンプル時間"));
    assert!(error("zpk(1i, -1, 1)").contains("共役"));
    assert!(error("tf2ss([1 2 3], [1 1])").contains("プロパーでない"));
    assert!(error("feedback(tf(1, [1 1]), 1, 2)").contains("+1"));
    assert!(error("tf(1, [1 1]) + 1i").contains("複素数"));
    assert!(error("G = tf(1, [1 1]); G.num = 2").contains("フィールドには代入できません"));
    assert!(error("G = tf(1, [1 1]); [G, G]").contains("並べられません"));
}

#[test]
fn analysis() {
    holds("p = pole(tf(1, [1 3 2])); isequal(sort(p), [-2; -1])");
    holds("[z, k] = zero(tf([2 4], [1 3 2])); z == -2 && k == 2");
    holds("isempty(zero(tf(1, [1 1])))");
    holds("dcgain(tf([1 3], [1 3 2])) == 1.5");
    holds("dcgain(tf(1, [1 0])) == Inf");
    holds("abs(dcgain(tf([1 0.5], [1 -0.5], 0.1)) - 3) < 1e-15");
    holds("isstable(tf(1, [1 2 1])) && ~isstable(tf(1, [1 -1])) && ~isstable(tf(1, [1 0 1]))");
    holds("isstable(tf(1, [1 -0.5], 1)) && ~isstable(tf(1, [1 -1.5], 1))");
    // minreal は近い極と零点を打ち消し、分母の先頭を 1 にする
    holds("G = minreal(tf([2 2], [2 6 4])); isequal(G.num, 1) && max(abs(G.den - [1 2])) < 1e-12");
    // damp: 固有角周波数の小さい順
    holds("[wn, zeta] = damp(tf(4, [1 2 4])); max(abs(wn - [2; 2])) < 1e-12 && max(abs(zeta - [0.5; 0.5])) < 1e-12");
    holds("[wn, zeta] = damp(tf(1, [1 3 2])); max(abs(wn - [1; 2])) < 1e-12 && isequal(zeta, [1; 1])");
    let table = run("damp(tf(4, [1 2 4]))");
    assert!(table.contains("減衰比") && table.contains("5.00e-01") && table.contains("2.00e+00"), "{table}");
}

#[test]
fn partial_fractions() {
    holds("[r, p, k] = residue([1 3], [1 3 2]); max(abs(r - [-1; 2])) < 1e-12 && max(abs(p - [-2; -1])) < 1e-12 && isempty(k)");
    // 重根: (s+1), (s+1)^2 の順。SciPy: r = [-4, 3], p = [-1, -1], k = 2
    holds("[r, p, k] = residue([2 0 1], [1 2 1]); max(abs(r - [-4; 3])) < 1e-9 && max(abs(p + 1)) < 1e-9 && k == 2");
    holds("[r, p, k] = residue(1, [1 3 3 1]); max(abs(r - [0; 0; 1])) < 1e-6 && max(abs(p + 1)) < 1e-5");
    // 複素数の極と、2 次の直達項。SciPy: r = -0.5 ∓ 0.9449111825230682i（p = -0.5 ± 1.3228756555322951i）、k = [1 -1]
    holds(
        "[r, p, k] = residue([1 0 0 0], [1 1 2]); isequal(k, [1 -1]) && max(abs(real(r) + 0.5)) < 1e-12 && max(abs(abs(imag(r)) - 0.9449111825230682)) < 1e-12",
    );
    holds("[r, p] = residue([1 0 0 0], [1 1 2]); max(abs(imag(r) .* sign(imag(p)) + 0.9449111825230682)) < 1e-12");
    // SciPy: r = [1.331960724338104, -0.665250570205906, -1.416710154132198]、p = [-0.4092790258633368, -1.1644360909855398, 1.5737151168488783]、k = -1.25
    holds(
        "[r, p, k] = residue([5 3 -2 7], [-4 0 8 3]); [p, i] = sort(p); r = r(i); \
         max(abs(r - [-0.665250570205906; 1.331960724338104; -1.416710154132198])) < 1e-12 && \
         max(abs(p - [-1.1644360909855398; -0.4092790258633368; 1.5737151168488783])) < 1e-12 && k == -1.25",
    );
}

#[test]
fn state_space() {
    // SciPy の tf2ss と同じ可制御正準形
    holds("[A, B, C, D] = tf2ss([1 3], [2 4 6]); isequal(A, [-2 -3; 1 0]) && isequal(B, [1; 0]) && isequal(C, [0.5 1.5]) && D == 0");
    holds("[A, B, C, D] = tf2ss(tf([2 1 3], [1 4 6])); isequal(A, [-4 -6; 1 0]) && isequal(C, [-7 -9]) && D == 2");
    holds("[num, den] = ss2tf([0 1; -2 -3], [0; 1], [1 0], 0); max(abs(num - [0 0 1])) < 1e-12 && max(abs(den - [1 3 2])) < 1e-12");
    // SciPy: num = [0.5 4 12.5 15]、den = [1 6 11 4]
    holds(
        "[num, den] = ss2tf([-1 2 0; 0 -2 1; 1 0 -3], [1; 0; 2], [1 1 0], 0.5); \
         max(abs(num - [0.5 4 12.5 15])) < 1e-10 && max(abs(den - [1 6 11 4])) < 1e-10",
    );
}

// 表示を目で確かめる: cargo test -p modelab-lang --test control show -- --ignored --nocapture
#[test]
#[ignore]
fn show() {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/scipy_v5.mat");
    let src = format!("load('{fixtures}', 's', 'G'); s, G, H = tf([1 -2.5 0], [3 0 0 1.25]), D = tf([0.2 0.1], [1 -1.2 0.5], 0.01)");
    print!("{}", run(&src));
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/phase2");
    print!("{}", run(&format!("cd('{dir}'); tf_basics")));
    let _ = std::fs::remove_file(format!("{dir}/systems.mat"));
}
