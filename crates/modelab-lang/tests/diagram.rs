// ブロック線図の導出（loop-canvas の derive.test.ts から移したもの）と、diagtf のテスト（フェーズ 3）。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use modelab_lang::diagram::{self, BlockPorts, Diagram, Node, Point, PortRef, Side, Sign, SignalRef, SumInput, Terminal, Wire};
use modelab_lang::{Interp, Output};

// ==== 図を短く書くための部品（位置は使わないので原点に置く） ====

const AT: Point = Point { x: 0.0, y: 0.0 };

fn input(id: &str, label: &str) -> Node {
    Node::Input { id: id.into(), label: label.into(), position: AT }
}

fn output(id: &str, label: &str) -> Node {
    Node::Output { id: id.into(), label: label.into(), position: AT }
}

fn block(id: &str, symbol: &str) -> Node {
    Node::Block { id: id.into(), symbol: symbol.into(), expr: None, reference: None, ports: None, flipped: false, position: AT }
}

fn branch(id: &str) -> Node {
    Node::Branch { id: id.into(), position: AT }
}

// signs は入力ごとの符号。"+-" なら 左から＋、下から−
fn sum(id: &str, signs: &str) -> Node {
    let sides = [Side::Left, Side::Bottom, Side::Top];
    let inputs = signs.chars().enumerate().map(|(i, c)| SumInput { side: sides[i], sign: if c == '+' { Sign::Plus } else { Sign::Minus } }).collect();
    Node::Sum { id: id.into(), inputs, output_side: Side::Right, position: AT }
}

// 信号線は "from>to"。ポートを省くと、出力側は "out"、入力側は "in"。末尾の "#ラベル" はラベル
fn diagram_of(nodes: Vec<Node>, wires: &[&str]) -> Diagram {
    let wires = wires
        .iter()
        .enumerate()
        .map(|(i, spec)| {
            let (route, label) = match spec.split_once('#') {
                Some((r, l)) => (r, Some(l.to_string())),
                None => (*spec, None),
            };
            let (from, to) = route.split_once('>').unwrap();
            let port = |s: &str, default: &str| match s.split_once('.') {
                Some((n, p)) => PortRef { node_id: n.into(), port: p.into() },
                None => PortRef { node_id: s.into(), port: default.into() },
            };
            Wire { id: format!("w{}", i + 1), from: port(from, "out"), to: port(to, "in"), label, waypoints: None }
        })
        .collect();
    Diagram { version: 2, ts: None, nodes, wires, parameters: None }
}

fn to_output(id: &str) -> SignalRef {
    SignalRef::Output { node_id: id.into() }
}

// 伝達関数の文字の形（エラーならその文）
fn tf_text(d: &Diagram, input: &str, target: &SignalRef) -> String {
    let derivation = diagram::derive(d, input, target);
    match derivation.result {
        Some(r) => diagram::fraction_text(&r.numerator, &r.denominator),
        None => derivation.error.unwrap(),
    }
}

// 動作確認用のフィードバック系（loop-canvas の sampleDiagram）: Y/R = G/(1+GH)
fn sample() -> Diagram {
    diagram_of(
        vec![input("r", "R(s)"), sum("s", "+-"), block("g", "G"), branch("b"), output("y", "Y(s)"), block("h", "H")],
        &["r>s.in0", "s>g#E(s)", "g>b", "b>y", "b>h", "h>s.in1"],
    )
}

#[test]
fn textbook_examples() {
    let d = sample();
    assert_eq!(tf_text(&d, "r", &to_output("y")), "G/(1 + G*H)");
    let r = diagram::derive(&d, "r", &to_output("y")).result.unwrap();
    assert_eq!(r.paths.iter().map(|p| p.gain.text()).collect::<Vec<_>>(), ["G"]);
    assert_eq!(r.loops.iter().map(|l| l.gain.text()).collect::<Vec<_>>(), ["-G*H"]);
    // 偏差: ラベル付きの信号線を出力に選ぶ
    assert_eq!(tf_text(&d, "r", &SignalRef::Wire { wire_id: "w2".into() }), "1/(1 + G*H)");

    // 入れ子のループ
    let d = diagram_of(
        vec![
            input("r", "r"),
            sum("s1", "+-"),
            block("g1", "G_1"),
            sum("s2", "+-"),
            block("g2", "G_2"),
            branch("b2"),
            block("g3", "G_3"),
            branch("b1"),
            output("y", "y"),
            block("h1", "H_1"),
            block("h2", "H_2"),
        ],
        &["r>s1.in0", "s1>g1", "g1>s2.in0", "s2>g2", "g2>b2", "b2>g3", "g3>b1", "b1>y", "b2>h1", "h1>s2.in1", "b1>h2", "h2>s1.in1"],
    );
    let r = diagram::derive(&d, "r", &to_output("y"));
    assert_eq!(tf_text(&d, "r", &to_output("y")), "G_1*G_2*G_3/(1 + G_2*H_1 + G_1*G_2*G_3*H_2)");
    assert!(r.result.unwrap().non_touching.is_empty());

    // 互いに接しないループ
    let d = diagram_of(
        vec![
            input("r", "r"),
            sum("s1", "+-"),
            block("g1", "G_1"),
            branch("b1"),
            block("h1", "H_1"),
            sum("s2", "+-"),
            block("g2", "G_2"),
            branch("b2"),
            block("h2", "H_2"),
            output("y", "y"),
        ],
        &["r>s1.in0", "s1>g1", "g1>b1", "b1>h1", "h1>s1.in1", "b1>s2.in0", "s2>g2", "g2>b2", "b2>h2", "h2>s2.in1", "b2>y"],
    );
    assert_eq!(tf_text(&d, "r", &to_output("y")), "G_1*G_2/(1 + G_1*H_1 + G_2*H_2 + G_1*G_2*H_1*H_2)");
    let r = diagram::derive(&d, "r", &to_output("y")).result.unwrap();
    assert_eq!(r.non_touching.iter().map(|c| c.loops.clone()).collect::<Vec<_>>(), [vec![0, 1]]);

    // 並列な経路
    let d = diagram_of(
        vec![input("r", "r"), branch("b"), block("g1", "G_1"), block("g2", "G_2"), sum("s", "++"), output("y", "y")],
        &["r>b", "b>g1", "b>g2", "g1>s.in0", "g2>s.in1", "s>y"],
    );
    assert_eq!(tf_text(&d, "r", &to_output("y")), "G_1 + G_2");
    assert_eq!(diagram::derive(&d, "r", &to_output("y")).result.unwrap().paths.len(), 2);

    // 外乱のある系（ほかの入力は 0 とみなす）
    let d = diagram_of(
        vec![
            input("r", "R(s)"),
            input("d", "D(s)"),
            sum("s1", "+-"),
            block("c", "C"),
            sum("s2", "++"),
            block("g", "G"),
            branch("b"),
            output("y", "Y(s)"),
            block("h", "H"),
        ],
        &["r>s1.in0", "s1>c", "c>s2.in0", "d>s2.in1", "s2>g", "g>b", "b>y", "b>h", "h>s1.in1"],
    );
    assert_eq!(tf_text(&d, "r", &to_output("y")), "C*G/(1 + C*G*H)");
    assert_eq!(tf_text(&d, "d", &to_output("y")), "G/(1 + C*G*H)");
}

#[test]
fn special_cases() {
    // 同じ信号が加え合わせ点の 2 つの入力に入る（並列な枝）と、経路は 2 本
    let d = diagram_of(vec![input("r", "r"), branch("b"), sum("s", "++"), output("y", "y")], &["r>b", "b>s.in0", "b>s.in1", "s>y"]);
    assert_eq!(tf_text(&d, "r", &to_output("y")), "2");
    // 加え合わせ点の出力が自分の入力に戻る（自己ループ）
    let d = diagram_of(vec![input("r", "r"), sum("s", "+-"), branch("b"), output("y", "y")], &["r>s.in0", "s>b", "b>y", "b>s.in1"]);
    assert_eq!(tf_text(&d, "r", &to_output("y")), "1/2");
    // ループゲインがちょうど 1 なら Δ = 0
    let d = diagram_of(vec![input("r", "r"), sum("s", "++"), branch("b"), output("y", "y")], &["r>s.in0", "s>b", "b>y", "b>s.in1"]);
    assert!(tf_text(&d, "r", &to_output("y")).contains("Δ = 0"));
    // 入力から出力へ経路がなければ 0
    let d = diagram_of(vec![input("r", "r"), input("u", "u"), block("g", "G"), output("y", "y")], &["u>g", "g>y"]);
    assert_eq!(tf_text(&d, "r", &to_output("y")), "0");
    assert!(diagram::derive(&d, "r", &to_output("y")).result.unwrap().paths.is_empty());
    // 出力が未接続ならエラーと、未接続の指摘
    let d = diagram_of(vec![input("r", "r"), output("y", "y")], &[]);
    let r = diagram::derive(&d, "r", &to_output("y"));
    assert!(r.error.unwrap().contains("つながっていません"));
    assert_eq!(r.issues.len(), 1);
    assert_eq!((r.issues[0].subject.as_str(), r.issues[0].message.as_str()), ("出力端子", "の入力が未接続です"));
    // 経路の強調表示には、入力端子から出力端子までの線とノードを含める
    let path = &diagram::derive(&sample(), "r", &to_output("y")).result.unwrap().paths[0];
    let mut nodes = path.elements.nodes.clone();
    nodes.sort();
    let mut wires = path.elements.wires.clone();
    wires.sort();
    assert_eq!((nodes, wires), (vec!["b", "g", "r", "s", "y"].into_iter().map(String::from).collect::<Vec<_>>(), vec!["w1", "w2", "w3", "w4"].into_iter().map(String::from).collect::<Vec<_>>()));
}

#[test]
fn derivation_json_matches_the_screen() {
    // 画面（TypeScript の Poly の型）と同じ形で JSON にする
    let r = diagram::derive(&sample(), "r", &to_output("y"));
    let json = serde_json::to_value(&r).unwrap();
    assert_eq!(json["result"]["numerator"], serde_json::json!([{ "coef": 1, "factors": [["G", 1]] }]));
    assert_eq!(json["result"]["denominator"], serde_json::json!([{ "coef": 1, "factors": [] }, { "coef": 1, "factors": [["G", 1], ["H", 1]] }]));
    assert_eq!(json["result"]["nonTouching"], serde_json::json!([]));
    assert!(json.get("error").is_none());
    let signal: SignalRef = serde_json::from_str(r#"{ "kind": "wire", "wireId": "w2" }"#).unwrap();
    assert_eq!(signal, SignalRef::Wire { wire_id: "w2".into() });
}

#[test]
fn reads_files() {
    // loop-canvas の図（version 1、parameters つき）も読める
    let v1 = r#"{ "version": 1, "nodes": [{ "id": "r", "kind": "input", "label": "R", "position": { "x": 0, "y": 0 } }], "wires": [], "parameters": { "K": 2 } }"#;
    let d = diagram::parse(v1).unwrap();
    assert_eq!((d.version, d.ts, d.parameters.unwrap()["K"]), (1, None, 2.0));
    assert!(diagram::parse(r#"{ "version": 3, "nodes": [], "wires": [] }"#).unwrap_err().message.contains("版 3"));
    assert!(diagram::parse(r#"{ "version": 2, "ts": -1, "nodes": [], "wires": [] }"#).unwrap_err().message.contains("サンプル時間"));
    assert!(diagram::parse("not json").unwrap_err().message.contains("読み込めません"));
    // 書き出して読み戻せる（ブロックの ref はキー "ref"）
    let mut d = sample();
    d.nodes.push(Node::Block { id: "k".into(), symbol: "K".into(), expr: Some("2".into()), reference: Some("child.mld".into()), ports: None, flipped: true, position: AT });
    let text = serde_json::to_string(&d).unwrap();
    assert!(text.contains(r#""ref":"child.mld""#) && text.contains(r#""outputSide":"right""#) && !text.contains("\"ts\""));
    assert_eq!(diagram::parse(&text).unwrap(), d);
}

// ==== diagtf ====

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("modelab-diagram-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(interp: &mut Interp, src: &str) -> String {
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

fn holds(interp: &mut Interp, src: &str) {
    assert_eq!(run(interp, &format!("{src};\ndisp(all(all(ans)))")), "   1\n", "{src}");
}

fn error(interp: &mut Interp, src: &str) -> String {
    interp.eval(src).error.unwrap_or_else(|| panic!("{src} はエラーにならない")).message.clone()
}

// インタプリタの現在のフォルダ
fn interp_dir(interp: &Interp) -> PathBuf {
    interp.cwd().to_path_buf()
}

// 図をファイルに書いたフォルダで、インタプリタを用意する
fn with_diagram(name: &str, d: &Diagram) -> Interp {
    let dir = temp_dir();
    std::fs::write(dir.join(name), serde_json::to_string_pretty(d).unwrap()).unwrap();
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    interp
}

fn with_expr(mut node: Node, text: &str) -> Node {
    if let Node::Block { expr, .. } = &mut node {
        *expr = Some(text.into());
    }
    node
}

#[test]
fn diagtf_numeric_and_symbolic() {
    let mut interp = with_diagram("loop.mld", &sample());
    // 式のないブロックは、記号と同じ名前の変数
    run(&mut interp, "G = tf(1, [1 1]); H = 2;");
    holds(&mut interp, "T = diagtf('loop.mld', 'R', 'Y'); isequal(T.num, 1) && max(abs(T.den - [1 3])) < 1e-12");
    holds(&mut interp, "T = diagtf('loop', 'R(s)', 'Y(s)'); dcgain(T) == 1/3");
    // ラベル付きの信号線を出力に: E/R = 1/(1 + GH) = (s+1)/(s+3)
    holds(&mut interp, "S = diagtf('loop.mld', 'R', 'E'); max(abs(S.num - [1 1])) < 1e-12 && max(abs(S.den - [1 3])) < 1e-12");
    holds(&mut interp, "strcmp(diagtf('loop.mld', 'R', 'Y', 'symbolic'), 'G/(1 + G*H)')");
    // 変数が足りなければ、その名前を示す
    run(&mut interp, "clear H");
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("ブロック「H」: H が定義されていません。"));
    assert!(error(&mut interp, "diagtf('loop.mld', 'X', 'Y')").contains("入力端子「X」がありません（R）"));
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Z')").contains("（Y、E）"));
    assert!(error(&mut interp, "diagtf('none.mld', 'R', 'Y')").contains("読めません"));
    run(&mut interp, "H = [1 2];");
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("伝達関数かスカラー"));
}

#[test]
fn diagtf_expressions() {
    // ブロックの式はワークスペースで評価する。s は伝達関数の変数（同じ名前の変数より優先する。ワークスペースは変えない）
    let mut d = sample();
    d.nodes[2] = with_expr(block("g", "G"), "K/(s*(s + 1))");
    d.nodes[5] = with_expr(block("h", "H"), "1");
    let mut interp = with_diagram("loop.mld", &d);
    run(&mut interp, "K = 2; s = 5;");
    holds(&mut interp, "T = diagtf('loop.mld', 'R', 'Y'); max(abs(T.num - 2)) < 1e-12 && max(abs(T.den - [1 1 2])) < 1e-12 && s == 5");
    assert!(error(&mut interp, "clear K; diagtf('loop.mld', 'R', 'Y')").contains("ブロック「G」: 変数または関数「K」が定義されていません"));
    // 離散時間の図では z が変数
    let mut d = sample();
    d.ts = Some(0.1);
    d.nodes[2] = with_expr(block("g", "G"), "0.5/(z - 0.5)");
    d.nodes[5] = with_expr(block("h", "H"), "1");
    let mut interp = with_diagram("loop.mld", &d);
    holds(&mut interp, "T = diagtf('loop.mld', 'R', 'Y'); T.Ts == 0.1 && max(abs(T.den - [1 0])) < 1e-12 && max(abs(T.num - 0.5)) < 1e-12");
    run(&mut interp, "clear all");
    let mut d = sample();
    d.nodes[2] = with_expr(block("g", "G"), "tf(1, [1 1], 0.2)");
    d.nodes[5] = with_expr(block("h", "H"), "1");
    let mut interp = with_diagram("loop.mld", &d);
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("連続時間の図に、離散時間の伝達関数は使えません"));
}

#[test]
fn pid_example() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/phase3");
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    let output = run(&mut interp, "pid");
    assert!(output.contains("ans =\n\n    'C*P/(1 + C*P)'\n") || output.contains("C*P/(1 + C*P)"), "{output}");
    // T = C P / (1 + C P)、C = (Kd s^2 + Kp s + Ki)/s、P = 1/(s+1)^2 → (0.5s^2 + 2s + 1)/(s^3 + 2.5s^2 + 3s + 1)
    holds(&mut interp, "max(abs(T.num - [0.5 2 1])) < 1e-9 && max(abs(T.den - [1 2.5 3 1])) < 1e-9");
    assert_eq!(interp.figure(2).unwrap().axes[0].series.len(), 2);
}

#[test]
fn numeric_problems_by_block() {
    // 伝達関数のパネルでは、値の決まらないブロックを記号ごとに受け取り、図の上で強調する
    let mut d = sample();
    d.nodes[2] = with_expr(block("g", "G"), "K/s");
    let mut interp = with_diagram("loop.mld", &d);
    let derived = diagram::derive(&d, "r", &to_output("y")).result.unwrap();
    match diagram::numeric_checked(&mut interp, &d, &derived, &diagram::Place::in_dir(&std::env::temp_dir())) {
        Err(diagram::NumericError::Blocks(problems)) => {
            let symbols: Vec<&str> = problems.iter().map(|p| p.symbol.as_str()).collect();
            assert_eq!(symbols, ["G", "H"]);
            assert!(problems[0].message.contains("「K」が定義されていません") && problems[1].message == "H が定義されていません", "{problems:?}");
        }
        other => panic!("{other:?}"),
    }
    run(&mut interp, "K = 2; H = 1;");
    let g = diagram::numeric_checked(&mut interp, &d, &derived, &diagram::Place::in_dir(&std::env::temp_dir())).unwrap();
    assert_eq!(g.tex(), "\\frac{2}{s + 2}");
}

#[test]
fn response_panel_variables() {
    // 応答パネルの入力欄に出す変数: 式に出てくる名前（関数と s は除く）を出てくる順に。まだ決まっていなければ値なし
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/phase3");
    let text = std::fs::read_to_string(dir.join("pid.mld")).unwrap();
    let mut d = diagram::parse(&text).unwrap();
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    let names = |vars: Vec<diagram::DiagramVariable>| vars.into_iter().map(|v| (v.name, v.value)).collect::<Vec<_>>();
    assert_eq!(names(diagram::variables(&mut interp, &d, &diagram::Place::in_dir(&dir))), [("Kp".into(), None), ("Ki".into(), None), ("Kd".into(), None)]);
    // 式のないブロック（P）は、変数がスカラーのときだけ。伝達関数やベクトルの変数は出さない
    run(&mut interp, "Kp = 2; Ki = [1 2]; P = 3;");
    assert_eq!(names(diagram::variables(&mut interp, &d, &diagram::Place::in_dir(&dir))), [("Kp".into(), Some(2.0)), ("Kd".into(), None), ("P".into(), Some(3.0))]);
    run(&mut interp, "P = tf(1, [1 1]);");
    assert!(!diagram::variables(&mut interp, &d, &diagram::Place::in_dir(&dir)).iter().any(|v| v.name == "P"));
    // 関数（tf）と、離散時間の図の z は除く
    if let Node::Block { expr, .. } = &mut d.nodes[2] {
        *expr = Some("K*tf(1, [1 a]) + z".into());
    }
    d.ts = Some(0.1);
    assert_eq!(names(diagram::variables(&mut interp, &d, &diagram::Place::in_dir(&dir))), [("K".into(), None), ("a".into(), None)]);
}

// 中身の図（サブシステム）: 入力 → P → 出力
fn subsystem_diagram(expr: &str) -> Diagram {
    diagram_of(vec![input("u", "U(s)"), with_expr(block("p", "P"), expr), output("y", "Y(s)")], &["u>p", "p>y"])
}

fn with_ref(mut node: Node, file: &str) -> Node {
    if let Node::Block { reference, .. } = &mut node {
        *reference = Some(file.into());
    }
    node
}

#[test]
fn subsystems() {
    // 親の図の G は中身の図 plant.mld（K/(s+1)）。H = 1 の負帰還で T = K/(s + 1 + K)
    let mut parent = sample();
    parent.nodes[2] = with_expr(with_ref(block("g", "G"), "plant.mld"), "1");
    parent.nodes[5] = with_expr(block("h", "H"), "1");
    let mut interp = with_diagram("loop.mld", &parent);
    let dir = interp_dir(&interp);
    std::fs::write(dir.join("plant.mld"), serde_json::to_string(&subsystem_diagram("K/(s + 1)")).unwrap()).unwrap();
    run(&mut interp, "K = 2;");
    // 中身の図を優先する（G の式 "1" は使わない）。記号の形は G のまま
    holds(&mut interp, "T = diagtf('loop.mld', 'R', 'Y'); isequal(T.num, 2) && max(abs(T.den - [1 3])) < 1e-12");
    holds(&mut interp, "strcmp(diagtf('loop.mld', 'R', 'Y', 'symbolic'), 'G/(1 + G*H)')");
    // 中身の図の変数も、応答パネルの入力欄に出す
    let names: Vec<String> = diagram::variables(&mut interp, &parent, &diagram::Place::of_file(&dir.join("loop.mld"))).into_iter().map(|v| v.name).collect();
    assert_eq!(names, ["K"]);
    // 中身の図の問題は、親の図のブロックの問題として知らせる
    run(&mut interp, "clear K");
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("ブロック「G」: 中身の図 plant.mld のブロック「P」: 変数または関数「K」が定義されていません"));
    std::fs::write(dir.join("plant.mld"), serde_json::to_string(&diagram_of(vec![input("u", "U"), input("v", "V"), output("y", "Y")], &[])).unwrap()).unwrap();
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("ブロックのポートが合いません"));
    std::fs::remove_file(dir.join("plant.mld")).unwrap();
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("中身の図 plant.mld を読めません"));
    // 連続・離散が違う中身の図
    let mut discrete = subsystem_diagram("1");
    discrete.ts = Some(0.1);
    std::fs::write(dir.join("plant.mld"), serde_json::to_string(&discrete).unwrap()).unwrap();
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("サンプル時間"));
    // 中身の図の中身の図（入れ子）と、循環
    let mut middle = subsystem_diagram("");
    middle.nodes[1] = with_ref(block("p", "P"), "inner.mld");
    std::fs::write(dir.join("plant.mld"), serde_json::to_string(&middle).unwrap()).unwrap();
    std::fs::write(dir.join("inner.mld"), serde_json::to_string(&subsystem_diagram("3/(s + 2)")).unwrap()).unwrap();
    holds(&mut interp, "T = diagtf('loop.mld', 'R', 'Y'); isequal(T.num, 3) && max(abs(T.den - [1 5])) < 1e-12");
    let mut cyclic = subsystem_diagram("");
    cyclic.nodes[1] = with_ref(block("p", "P"), "loop.mld");
    std::fs::write(dir.join("inner.mld"), serde_json::to_string(&cyclic).unwrap()).unwrap();
    assert!(error(&mut interp, "diagtf('loop.mld', 'R', 'Y')").contains("循環"));
}

fn mimo(id: &str, symbol: &str, file: &str, inputs: &[&str], outputs: &[&str]) -> Node {
    let terminals = |names: &[&str]| names.iter().map(|n| Terminal { id: n.to_string(), label: n.to_uppercase() }).collect();
    let mut node = with_ref(block(id, symbol), file);
    if let Node::Block { ports, .. } = &mut node {
        *ports = Some(BlockPorts { inputs: terminals(inputs), outputs: terminals(outputs) });
    }
    node
}

fn from_ws(id: &str, variable: &str) -> Node {
    Node::FromWorkspace { id: id.into(), variable: variable.into(), label: None, position: AT }
}

fn to_ws(id: &str, variable: &str) -> Node {
    Node::ToWorkspace { id: id.into(), variable: variable.into(), label: None, position: AT }
}

// 2 入力 2 出力の中身の図: y1 = A u1 + B u2、y2 = C u1
fn plant22() -> Diagram {
    diagram_of(
        vec![
            input("u1", "U_1(s)"),
            input("u2", "U_2(s)"),
            branch("b"),
            with_expr(block("a", "A"), "1/(s+1)"),
            with_expr(block("bb", "B"), "2/(s+2)"),
            with_expr(block("c", "C"), "3/(s+3)"),
            sum("s", "++"),
            output("y1", "Y_1(s)"),
            output("y2", "Y_2(s)"),
        ],
        &["u1>b", "b>a", "b>c", "u2>bb", "a>s.in0", "bb>s.in1", "s>y1", "c>y2"],
    )
}

#[test]
fn mimo_subsystems() {
    // y1 を u2 に K を通して戻す: T1 = A/(1 - B K)、T2 = C
    let parent = diagram_of(
        vec![input("r", "R"), mimo("g", "G", "plant.mld", &["u1", "u2"], &["y1", "y2"]), branch("b"), with_expr(block("k", "K"), "-1"), output("z1", "Z1"), output("z2", "Z2")],
        &["r>g.in_u1", "g.out_y1>b", "b>z1", "b>k", "k>g.in_u2", "g.out_y2>z2"],
    );
    let mut interp = with_diagram("loop.mld", &parent);
    let dir = interp_dir(&interp);
    std::fs::write(dir.join("plant.mld"), serde_json::to_string(&plant22()).unwrap()).unwrap();
    holds(&mut interp, "strcmp(diagtf('loop.mld', 'R', 'Z1', 'symbolic'), 'G_{1,1}/(1 - G_{1,2}*K)')");
    holds(&mut interp, "s = tf('s'); T = diagtf('loop.mld', 'R', 'Z1'); E = minreal(feedback(1, 2/(s+2)) / (s+1)); max(abs(T.num - E.num)) < 1e-9 && max(abs(T.den - E.den)) < 1e-9");
    // 中身の図で u2 から y2 への経路はない（0）
    holds(&mut interp, "T = diagtf('loop.mld', 'R', 'Z2'); max(abs(T.num - 3)) < 1e-9 && max(abs(T.den - [1 3])) < 1e-9");
    // 端子が変わった中身の図
    std::fs::write(dir.join("plant.mld"), serde_json::to_string(&subsystem_diagram("1")).unwrap()).unwrap();
    let message = error(&mut interp, "diagtf('loop.mld', 'R', 'Z1')");
    assert!(message.contains("ブロック「G」: 中身の図 plant.mld の端子と"), "{message}");
    // 添字のある記号と、つながっていないポート
    let d = diagram_of(vec![input("r", "R"), mimo("g", "G_1", "plant.mld", &["u1", "u2"], &["y1"]), output("y", "Y")], &["r>g.in_u1", "g.out_y1>y"]);
    let derivation = diagram::derive(&d, "r", &to_output("y"));
    assert_eq!(diagram::fraction_text(&derivation.result.as_ref().unwrap().numerator, &derivation.result.as_ref().unwrap().denominator), "G_{1;1,1}");
    assert_eq!(derivation.issues.iter().map(|i| i.message.as_str()).collect::<Vec<_>>(), ["の入力 U2 が未接続です"]);
    // JSON の読み書きで変わらない
    assert_eq!(diagram::parse(&serde_json::to_string(&parent).unwrap()).unwrap(), parent);
}

#[test]
fn simulation() {
    // r → 誤差 → 1/(s+1) → y（負帰還）と、外乱 d を出力に足す
    let nodes = vec![from_ws("r", "r"), from_ws("d", "[t' 0.5*t']"), sum("e", "+-"), with_expr(block("g", "G"), "K/(s+1)"), sum("a", "++"), branch("b"), to_ws("y", "y"), branch("eb"), to_ws("ev", "err")];
    let wires = ["r>e.in0", "e>eb", "eb>g", "eb>ev", "g>a.in0", "d>a.in1", "a>b", "b>y", "b>e.in1"];
    let mut interp = with_diagram("loop.mld", &diagram_of(nodes, &wires));
    run(&mut interp, "K = 2; t = 0:0.01:5; r = [t' ones(size(t))'];");
    run(&mut interp, "sim('loop.mld')");
    holds(&mut interp, "s = tf('s'); G = 2/(s+1); e1 = lsim(feedback(G,1), ones(size(t)), t) + lsim(feedback(1,G), 0.5*t, t); isequal(size(y), [501 2]) && max(abs(y(:,1) - t')) < 1e-12 && max(abs(y(:,2) - e1)) < 1e-9");
    holds(&mut interp, "max(abs(err(:,2) - (1 - y(:,2)))) < 1e-9");
    // 時刻の違う信号は、合わせた時刻で計算し、短い方は最後の値のまま
    run(&mut interp, "r = [0 1; 2 1]; sim('loop')");
    holds(&mut interp, "abs(y(end,1) - 5) < 1e-12 && max(abs(y(:,2) - e1)) < 1e-9");
    // 図の中の伝達関数も、From・To の変数の名前で求められる
    holds(&mut interp, "T = diagtf('loop.mld', 'r', 'y'); max(abs(T.den - [1 3])) < 1e-9");
    // エラーのときは、変数を変えない
    run(&mut interp, "y = 7;");
    run(&mut interp, "r = 1:5;");
    assert!(error(&mut interp, "sim('loop.mld')").contains("From Workspace「r」は、1 列目が時刻"));
    run(&mut interp, "clear r");
    assert!(error(&mut interp, "sim('loop.mld')").contains("From Workspace「r」"));
    run(&mut interp, "r = [0 1; 1 1]; clear K");
    assert!(error(&mut interp, "sim('loop.mld')").contains("ブロック「G」"));
    holds(&mut interp, "isequal(y, 7)");
    let mut interp = with_diagram("none.mld", &subsystem_diagram("1"));
    assert!(error(&mut interp, "sim('none.mld')").contains("From Workspace と To Workspace"));
    let mut interp = with_diagram("twice.mld", &diagram_of(vec![from_ws("r", "r"), branch("b"), to_ws("p", "y"), to_ws("q", "y")], &["r>b", "b>p", "b>q"]));
    assert!(error(&mut interp, "r = [0 1; 1 1]; sim('twice.mld')").contains("2 つあります"));
}

#[test]
fn simulation_can_be_stopped() {
    let d = diagram_of(vec![from_ws("r", "r"), with_expr(block("g", "G"), "1/(s+1)"), to_ws("y", "y")], &["r>g", "g>y"]);
    let mut interp = with_diagram("d.mld", &d);
    run(&mut interp, "r = [0 1; 1 1]; y = 7;");
    let place = diagram::Place::in_dir(&interp_dir(&interp));
    interp.interrupt_flag().store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(diagram::simulate(&mut interp, &d, &place).unwrap_err().message, "中断しました。");
    holds(&mut interp, "isequal(y, 7)");
}

#[test]
fn workspace_labels() {
    // ラベルでも変数の名前でも探せる。シミュレーションは変数を使う
    let (mut from, mut to) = (from_ws("a", "ref_data"), to_ws("b", "out_data"));
    for node in [&mut from, &mut to] {
        match node {
            Node::FromWorkspace { label, .. } => *label = Some("R(s)".into()),
            Node::ToWorkspace { label, .. } => *label = Some("Y(s)".into()),
            _ => unreachable!(),
        }
    }
    let d = diagram_of(vec![from, with_expr(block("g", "G"), "2"), to], &["a>g", "g>b"]);
    assert_eq!(diagram::parse(&serde_json::to_string(&d).unwrap()).unwrap(), d);
    let mut interp = with_diagram("d.mld", &d);
    holds(&mut interp, "strcmp(diagtf('d.mld', 'R', 'Y', 'symbolic'), 'G') && strcmp(diagtf('d.mld', 'ref_data', 'out_data', 'symbolic'), 'G')");
    holds(&mut interp, "ref_data = [0 1; 1 3]; sim('d.mld'); isequal(out_data, [0 2; 1 6])");
    assert!(error(&mut interp, "diagtf('d.mld', 'Q', 'Y')").contains("（R）"));
}

#[test]
fn simulation_with_subsystems() {
    // 中身の図の中の From Workspace と To Workspace も働く。同じ中身を 2 回使ってもよい
    let mut child = plant22();
    child.nodes.push(to_ws("w", "inner"));
    child.nodes.push(branch("wb"));
    child.wires.retain(|w| w.id != "w8");
    child.wires.extend(diagram_of(vec![], &["c>wb", "wb>y2", "wb>w"]).wires.into_iter().enumerate().map(|(i, mut w)| {
        w.id = format!("x{i}");
        w
    }));
    let parent = diagram_of(vec![from_ws("r", "r"), branch("b"), mimo("g", "G", "plant.mld", &["u1", "u2"], &["y1", "y2"]), to_ws("p", "p"), to_ws("q", "q")], &["r>b", "b>g.in_u1", "b>g.in_u2", "g.out_y1>p", "g.out_y2>q"]);
    let mut interp = with_diagram("loop.mld", &parent);
    let dir = interp_dir(&interp);
    std::fs::write(dir.join("plant.mld"), serde_json::to_string(&child).unwrap()).unwrap();
    run(&mut interp, "t = 0:0.05:4; r = [t' sin(t)']; sim('loop.mld'); s = tf('s');");
    holds(&mut interp, "max(abs(p(:,2) - lsim(1/(s+1) + 2/(s+2), sin(t), t))) < 1e-9");
    holds(&mut interp, "max(abs(q(:,2) - lsim(3/(s+3), sin(t), t))) < 1e-9 && isequal(inner, q)");
}

#[test]
fn discrete_simulation() {
    let mut d = diagram_of(vec![from_ws("r", "r"), with_expr(block("g", "G"), "0.5/(z-0.5)"), to_ws("y", "y")], &["r>g", "g>y"]);
    d.ts = Some(0.1);
    let mut interp = with_diagram("d.mld", &d);
    run(&mut interp, "t = 0:0.1:1; r = [t' ones(size(t))']; sim('d.mld')");
    holds(&mut interp, "max(abs(y(:,2)' - (1 - 0.5.^(0:10)))) < 1e-12");
    assert!(error(&mut interp, "r = [0 1; 1 1]; sim('d.mld')").contains("0.1 おき"));
}

#[test]
fn servo_example() {
    // T = Kp Km / (Tm s^2 + s + Kp Km) = 8/(0.5 s^2 + s + 8) → 分母の先頭を 1 にして 16/(s^2 + 2s + 16)
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/phase3");
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    let output = run(&mut interp, "servo");
    assert!(output.contains("C*M/(1 + C*M)"), "{output}");
    holds(&mut interp, "max(abs(T.num - 16)) < 1e-9 && max(abs(T.den - [1 2 16])) < 1e-9");
    // 中身の図だけ: Km/(s(Tm s + 1)) = 2/(0.5 s^2 + s) → 4/(s^2 + 2s)
    holds(&mut interp, "max(abs(M.num - 4)) < 1e-12 && max(abs(M.den - [1 2 0])) < 1e-12");
}

// 表示を目で確かめる: cargo test -p modelab-lang --test diagram show -- --ignored --nocapture
#[test]
#[ignore]
fn show() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/phase3");
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    print!("{}", run(&mut interp, "pid"));
}
