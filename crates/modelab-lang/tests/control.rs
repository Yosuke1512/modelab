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

#[test]
fn frequency_response() {
    // SciPy の bode: 1/(s^2+2s+1) の w = [0.1 1 10] で、ゲイン [-0.086427475652853 -6.020599913279624 -40.086427475652854] dB、
    // 位相 [-11.421186274999286 -90 -168.57881372500074] 度
    holds(
        "[mag, ph, w] = bode(tf(1, [1 2 1]), [0.1 1 10]); \
         max(abs(20*log10(mag) - [-0.086427475652853; -6.020599913279624; -40.086427475652854])) < 1e-12 && \
         max(abs(ph - [-11.421186274999286; -90; -168.57881372500074])) < 1e-12 && isequal(w, [0.1; 1; 10])",
    );
    // (s+1)/s^2 は -180° から始まる（SciPy: [-174.28940686250036 -135 -95.71059313749964]）
    holds("[~, ph] = bode(tf([1 1], [1 0 0]), [0.1 1 10]); max(abs(ph - [-174.28940686250036; -135; -95.71059313749964])) < 1e-12");
    // 1/(s+1)^4 は -360° まで回る
    holds("[~, ph] = bode(tf(1, [1 4 6 4 1]), [1 1000]); abs(ph(1) + 180) < 1e-9 && abs(ph(2) + 360) < 0.3");
    // 周波数を渡さなければ、極と零点の 1 decade 外側まで（1 decade あたり 80 点）
    holds("[~, ~, w] = bode(tf(1, [1 11 10])); abs(w(1) - 0.1) < 1e-12 && abs(w(end) - 100) < 1e-9 && numel(w) == 241");
    // 離散時間は π/Ts まで
    holds("[~, ~, w] = bode(tf(1, [1 -0.5], 0.1)); abs(w(end) - pi/0.1) < 1e-12");
    holds("H = freqresp(tf(1, [1 1]), [0 1]); abs(H(1) - 1) < 1e-15 && abs(H(2) - (0.5 - 0.5i)) < 1e-15");
    holds("abs(evalfr(tf(1, [1 1]), 1i) - (0.5 - 0.5i)) < 1e-15 && evalfr(tf([1 0], [1 2]), 2) == 0.5");
    holds("[re, im, w] = nyquist(tf(1, [1 1]), [0 1]); isequal(re, [1; 0.5]) && isequal(im, [0; -0.5])");
}

#[test]
fn stability_margins() {
    // 1/(s(s+1)(s+2)): Gm = 6（√2 rad/s）、Pm = 53.41078617769918°（0.44574795963189456 rad/s）
    holds(
        "[Gm, Pm, Wcg, Wcp] = margin(tf(1, [1 3 2 0])); \
         abs(Gm - 6) < 1e-12 && abs(Wcg - sqrt(2)) < 1e-12 && abs(Pm - 53.41078617769918) < 1e-10 && abs(Wcp - 0.44574795963189456) < 1e-12",
    );
    // 100/(s(s+1)(s+10)): Gm = 1.1（√10）、Pm = 1.5763281077508111°（3.0145428804977286）、むだ時間余裕 0.009126463501305743 秒
    holds(
        "S = allmargin(tf(100, [1 11 10 0])); \
         abs(S.GainMargin - 1.1) < 1e-12 && abs(S.GMFrequency - sqrt(10)) < 1e-12 && \
         abs(S.PhaseMargin - 1.5763281077508111) < 1e-9 && abs(S.PMFrequency - 3.0145428804977286) < 1e-12 && \
         abs(S.DelayMargin - 0.009126463501305743) < 1e-11 && S.Stable",
    );
    // ゲイン交差が 3 つある系: margin は |Pm| の最も小さいもの（-8.807264978095418°、2.469898715777668 rad/s）
    holds(
        "S = allmargin(tf([2 2], [1 0.2 4 0])); \
         max(abs(S.PhaseMargin - [122.28026376751109 134.51298534436228 -8.807264978095418])) < 1e-9 && \
         max(abs(S.PMFrequency - [0.6876169062209706 1.177617647659429 2.469898715777668])) < 1e-12 && \
         max(abs(S.DelayMargin - [3.1037532580159635 1.9935965511489697 2.481668376140809])) < 1e-9 && \
         abs(S.GainMargin - 0.5) < 1e-12 && abs(S.GMFrequency - sqrt(5)) < 1e-12 && ~S.Stable",
    );
    holds("[Gm, Pm, ~, Wcp] = margin(tf([2 2], [1 0.2 4 0])); abs(Pm + 8.807264978095418) < 1e-9 && abs(Wcp - 2.469898715777668) < 1e-12");
    holds(
        "S = allmargin(tf(50, conv([1 1], [1 0.4 25]))); \
         abs(S.GainMargin - 0.2112) < 1e-12 && abs(S.GMFrequency - 5.039841267341661) < 1e-12 && \
         max(abs(S.PhaseMargin - [109.9275484311429 102.83046463315992 -64.50587325228071])) < 1e-9",
    );
    // 離散時間: 0.05(z+0.9)/((z-1)(z-0.6))、Ts = 0.1。z = -1（π/Ts）でも負の実数になる
    holds(
        "S = allmargin(tf([0.05 0.045], conv([1 -1], [1 -0.6]), 0.1)); \
         max(abs(S.GainMargin - [8.88888888888889 640])) < 1e-9 && max(abs(S.GMFrequency - [9.547929321888176 pi/0.1])) < 1e-9 && \
         abs(S.PhaseMargin - 60.4436956484511) < 1e-9 && abs(S.PMFrequency - 2.1800313234680453) < 1e-12 && \
         abs(S.DelayMargin - 4.839111666802175) < 1e-9",
    );
    holds(
        "[Gm, Pm, Wcg, Wcp] = margin(tf(0.8, [1 -0.5 0], 0.2)); \
         abs(Gm - 1.25) < 1e-12 && abs(Wcg - 6.59058035826409) < 1e-12 && abs(Pm - 45.492710698341426) < 1e-9 && abs(Wcp - 4.573678679349871) < 1e-12",
    );
    // 交差がなければ Inf と NaN
    holds("[Gm, Pm, Wcg, Wcp] = margin(tf(0.5, [1 1])); Gm == Inf && Pm == Inf && isnan(Wcg) && isnan(Wcp)");
    holds("S = allmargin(tf(0.5, [1 1])); isempty(S.GainMargin) && isequal(size(S.PhaseMargin), [1 0]) && S.Stable");
}

#[test]
fn bandwidths() {
    holds("abs(bandwidth(tf(1, [1 1])) - 0.9976283451109839) < 1e-12");
    holds("abs(bandwidth(tf(1, [1 0.5 1])) - 1.483908451830684) < 1e-12");
    holds("abs(bandwidth(tf([2 1], [1 3 1])) - 1.2657900919471163) < 1e-12");
    holds("abs(bandwidth(tf(0.2, [1 -0.8], 0.1)) - 2.235416292616359) < 1e-10");
    holds("abs(bandwidth(tf(1, [1 1]), -20) - sqrt(99)) < 1e-12");
    holds("isnan(bandwidth(tf(1, [1 0]))) && bandwidth(tf(1, 1)) == Inf");
    assert!(error("bandwidth(tf(1, [1 1]), 3)").contains("負"));
}

#[test]
fn frequency_plots() {
    let mut interp = Interp::new();
    let outcome = interp.eval("G = tf(1, [1 2 1]); bode(G, tf(1, [1 1]), 'r--')");
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    let figure = interp.figure(1).unwrap();
    assert_eq!((figure.rows, figure.cols, figure.axes.len()), (2, 1, 2));
    let (mag, phase) = (&figure.axes[0], &figure.axes[1]);
    assert_eq!((mag.title.as_str(), mag.ylabel.as_str(), phase.xlabel.as_str()), ("ボード線図", "ゲイン (dB)", "周波数 (rad/s)"));
    assert_eq!((mag.series.len(), phase.series.len()), (2, 2));
    assert_eq!(mag.series[1].style.color.as_deref(), Some("r"));
    // hold on で線を足す
    interp.eval("hold on; bode(tf(1, [1 3]))");
    assert_eq!(interp.figure(1).unwrap().axes[0].series.len(), 3);
    // ナイキスト線図: ω < 0 と ω > 0 を 1 本にして、-1 の印を付ける。表示範囲は -1 を含む
    interp.eval("figure(2); nyquist(tf(1, [1 3 2 0]))");
    let axes = &interp.figure(2).unwrap().axes[0];
    assert_eq!((axes.title.as_str(), axes.series.len()), ("ナイキスト線図", 2));
    assert!(axes.series[0].x.iter().any(|x| x.is_nan()));
    let [x0, x1] = axes.xlim.unwrap();
    assert!(x0 < -1.0 && x1 > 0.0 && x1 < 2.0, "{x0} {x1}");
    // margin: タイトルに余裕、目安の線
    interp.eval("figure(3); margin(tf(1, [1 3 2 0]))");
    let figure = interp.figure(3).unwrap();
    assert_eq!(figure.axes[0].title, "Gm = 15.6 dB（1.41 rad/s）、Pm = 53.4°（0.446 rad/s）");
    assert_eq!(figure.axes[0].series.len(), 3);
    assert_eq!(figure.axes[1].series.len(), 3);
    // 位相余裕の目安の線は -180°
    assert!(figure.axes[1].series[1].y.iter().all(|y| (y + 180.0).abs() < 1e-9));
    assert!(error("[a, b] = bode(tf(1, [1 1]), tf(1, [1 2]))").contains("1 つだけ"));
    assert!(error("bode(1)").contains("伝達関数"));
    assert!(error("bode(tf(1, [1 1]), [-1 1])").contains("0 以上"));
}

// 表示を目で確かめる: cargo test -p modelab-lang --test control show -- --ignored --nocapture
#[test]
#[ignore]
fn show() {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/scipy_v5.mat");
    let src = format!("load('{fixtures}', 's', 'G'); s, G, H = tf([1 -2.5 0], [3 0 0 1.25]), D = tf([0.2 0.1], [1 -1.2 0.5], 0.01)");
    print!("{}", run(&src));
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/phase2");
    print!("{}", run(&format!("cd('{dir}'); tf_basics; frequency")));
    let _ = std::fs::remove_file(format!("{dir}/systems.mat"));
}
